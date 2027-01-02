//! The instances of a workflow and the records of its steps, in memory.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::time::{Duration, SystemTime};

use lunarlight_workflow::{
    Backoff, InstanceError, InstanceId, Instances, Journal, Started, Status, StopError, Work,
    WorkflowName,
};

use crate::awaited::awaited;
use crate::held::Held;

/// An [`Instances`] that runs nothing: it keeps each instance it is asked
/// to start, once under its id, and answers where one stands as the test
/// says. It can be told to fail.
#[derive(Debug, Default)]
pub struct FakeInstances {
    held: Held<Asked>,
}

#[derive(Default)]
struct Asked {
    instances: BTreeMap<(WorkflowName, InstanceId), Instance>,
    fails: Option<InstanceError>,
}

/// One instance: what it was started with, and where it stands.
struct Instance {
    input: Vec<u8>,
    status: Status,
}

impl FakeInstances {
    /// Fails the next call with `error`, with nothing started or read.
    pub fn fail_next(&self, error: InstanceError) {
        self.held.lock().fails = Some(error);
    }

    /// Where the instance `id` of `workflow` stands from now on. One that
    /// was not started stands nowhere, and is left so.
    pub fn stand(&self, workflow: &WorkflowName, id: &InstanceId, status: Status) {
        let mut held = self.held.lock();
        let key = (workflow.clone(), id.clone());
        if let Some(instance) = held.instances.get_mut(&key) {
            instance.status = status;
        }
    }

    /// The input the instance `id` of `workflow` was started with, as it
    /// was written; none where it was not started.
    #[must_use]
    pub fn input(&self, workflow: &WorkflowName, id: &InstanceId) -> Option<Vec<u8>> {
        let key = (workflow.clone(), id.clone());
        let held = self.held.lock();
        held.instances
            .get(&key)
            .map(|instance| instance.input.clone())
    }

    fn create_now(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
        input: Vec<u8>,
    ) -> Result<Started, InstanceError> {
        let mut held = self.held.lock();
        if let Some(error) = held.fails.take() {
            return Err(error);
        }
        let key = (workflow.clone(), id.clone());
        match held.instances.entry(key) {
            Entry::Occupied(_) => Ok(Started::Already),
            Entry::Vacant(free) => {
                let status = Status::Running;
                free.insert(Instance { input, status });
                Ok(Started::Created)
            }
        }
    }

    fn status_now(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
    ) -> Result<Option<Status>, InstanceError> {
        let mut held = self.held.lock();
        if let Some(error) = held.fails.take() {
            return Err(error);
        }
        let key = (workflow.clone(), id.clone());
        let instance = held.instances.get(&key);
        Ok(instance.map(|instance| instance.status.clone()))
    }
}

impl Instances for FakeInstances {
    async fn create(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
        input: Vec<u8>,
    ) -> Result<Started, InstanceError> {
        awaited(|| self.create_now(workflow, id, input)).await
    }

    async fn status(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
    ) -> Result<Option<Status>, InstanceError> {
        awaited(|| self.status_now(workflow, id)).await
    }
}

/// A [`Journal`] in memory: a step's work is done once and its record read
/// back after, and each sleep is over as it is asked for, unless the test
/// says that sleeps last. A wait for another version lasts always, as no
/// other comes. It can be told to fail.
#[derive(Debug, Default)]
pub struct FakeJournal {
    held: Held<Written>,
}

#[derive(Default)]
struct Written {
    records: BTreeMap<String, Vec<u8>>,
    slept: Vec<(String, Duration)>,
    noted: Vec<(String, String)>,
    until: Option<SystemTime>,
    stops: Option<StopError>,
}

impl FakeJournal {
    /// Stops the next step or sleep with `stop`, with nothing done or
    /// recorded.
    pub fn stop_next(&self, stop: StopError) {
        self.held.lock().stops = Some(stop);
    }

    /// Has each sleep last until `until` from now on, as a host whose
    /// runner does not wait for one says; or be over at once, with none.
    pub fn sleep_until(&self, until: Option<SystemTime>) {
        self.held.lock().until = until;
    }

    /// The key of every step that has a record, in their order.
    #[must_use]
    pub fn steps(&self) -> Vec<String> {
        self.held.lock().records.keys().cloned().collect()
    }

    /// Every sleep that was asked for, by its step and its wait, in the
    /// order they were asked for.
    #[must_use]
    pub fn slept(&self) -> Vec<(String, Duration)> {
        self.held.lock().slept.clone()
    }

    /// What was told of the instance, by the step it was told for, in the
    /// order it was told.
    #[must_use]
    pub fn noted(&self) -> Vec<(String, String)> {
        self.held.lock().noted.clone()
    }

    fn note_now(&self, step: &str, said: &str) -> Result<(), StopError> {
        let mut held = self.held.lock();
        if let Some(stop) = held.stops.take() {
            return Err(stop);
        }
        held.noted.push((step.to_owned(), said.to_owned()));
        Ok(())
    }

    /// The record of `step`, where it has one.
    fn read_now(&self, step: &str) -> Result<Option<Vec<u8>>, StopError> {
        let mut held = self.held.lock();
        match held.stops.take() {
            Some(stopped) => Err(stopped),
            None => Ok(held.records.get(step).cloned()),
        }
    }

    fn sleep_now(&self, step: &str, wait: Duration) -> Result<(), StopError> {
        let mut held = self.held.lock();
        if let Some(stopped) = held.stops.take() {
            return Err(stopped);
        }
        held.slept.push((step.to_owned(), wait));
        held.until
            .map_or(Ok(()), |until| Err(StopError::asleep(until)))
    }
}

impl FakeJournal {
    /// The first pass over what is kept at `step`, noted and slept after.
    fn unread_now(&self, step: &str, said: &str, waits: &Backoff) -> StopError {
        let pass = format!("{step}/unread/1");
        let mut held = self.held.lock();
        if let Some(stopped) = held.stops.take() {
            return stopped;
        }
        held.slept
            .push((format!("{pass}/wait"), waits.wait(0, None)));
        held.noted.push((pass, format!("{said}, after pass 1")));
        StopError::asleep(held.until.unwrap_or(SystemTime::UNIX_EPOCH))
    }
}

impl Journal for FakeJournal {
    fn start(&self) -> &'static str {
        "start"
    }

    async fn record(&self, step: &str, work: Work) -> Result<Vec<u8>, StopError> {
        if let Some(record) = awaited(|| self.read_now(step)).await? {
            return Ok(record);
        }
        let record = work.done().await;
        let mut held = self.held.lock();
        held.records.insert(step.to_owned(), record.clone());
        Ok(record)
    }

    async fn sleep(&self, step: &str, wait: Duration) -> Result<(), StopError> {
        awaited(|| self.sleep_now(step, wait)).await
    }

    async fn note(&self, step: &str, said: &str) -> Result<(), StopError> {
        awaited(|| self.note_now(step, said)).await
    }

    async fn unread(&self, step: &str, said: &str, waits: Backoff) -> StopError {
        awaited(|| self.unread_now(step, said, &waits)).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use lunarlight_rand::Undrawn;
    use lunarlight_workflow::{
        Attempt, Flow, STANDARD_TRIES, Steps, StopKind, WorkError, Workflow, Workflows,
    };

    use super::*;
    use crate::testing::finished;

    fn orders() -> WorkflowName {
        WorkflowName::new("orders").unwrap()
    }

    fn id(text: &str) -> InstanceId {
        InstanceId::new(text).unwrap()
    }

    #[test]
    fn an_instance_is_started_once_with_its_first_input_and_stands_as_it_is_told() {
        let (instances, flow) = (FakeInstances::default(), Flow::<String>::new(orders()));
        let one = id("o-1");
        let start = |input: &str| finished(flow.start(&instances, &one, &input.to_owned()));
        assert_eq!(finished(flow.status(&instances, &one)), Ok(None));
        assert_eq!(start("milk"), Ok(Started::Created));
        assert_eq!(start("bread"), Ok(Started::Already));
        let input = instances.input(&orders(), &one).unwrap();
        assert_eq!(input, b"milk");
        let stands = || finished(flow.status(&instances, &one)).unwrap();
        assert_eq!(stands(), Some(Status::Running));
        instances.stand(&orders(), &one, Status::Done);
        assert_eq!(stands(), Some(Status::Done));
        instances.stand(&orders(), &id("o-2"), Status::Done);
        assert_eq!(finished(flow.status(&instances, &id("o-2"))), Ok(None));
        assert_eq!(instances.input(&orders(), &id("o-2")), None);
    }

    #[test]
    fn a_call_told_to_fail_starts_and_reads_nothing_and_the_next_is_answered() {
        let (instances, one) = (FakeInstances::default(), id("o-1"));
        let away = InstanceError::unreached("the test took them away");
        let create = || finished(instances.create(&orders(), &one, b"milk".to_vec()));
        instances.fail_next(away.clone());
        assert_eq!(create(), Err(away.clone()));
        assert_eq!(create(), Ok(Started::Created));
        instances.fail_next(away.clone());
        let status = || finished(instances.status(&orders(), &one));
        assert_eq!(status(), Err(away));
        assert_eq!(status(), Ok(Some(Status::Running)));
        assert_eq!(format!("{instances:?}"), "FakeInstances { held: .. }");
    }

    /// A run of the instance `o-1` over `journal`, whose one step keeps the
    /// key of each try it works on in `worked`.
    fn ran(journal: &Arc<FakeJournal>, worked: &Arc<Mutex<Vec<String>>>) -> Result<(), StopError> {
        let worked = Arc::clone(worked);
        let body = move |steps: Steps, _: String| {
            let worked = Arc::clone(&worked);
            async move {
                let charge = move |attempt: Attempt| {
                    worked.lock().unwrap().push(attempt.key().to_owned());
                    async { Ok::<String, WorkError>("charged".to_owned()) }
                };
                steps.run("charge", STANDARD_TRIES.once(), charge).await?;
                Ok::<(), StopError>(())
            }
        };
        let workflow = Workflow::new(Flow::new(orders()), body);
        let workflows = Workflows::new().with(workflow).unwrap();
        let journal = Arc::clone(journal);
        finished(workflows.run(&orders(), &id("o-1"), b"milk", journal, Undrawn))
    }

    #[test]
    fn a_step_s_work_is_done_once_and_its_record_read_back() {
        let (journal, worked) = (Arc::new(FakeJournal::default()), Arc::default());
        assert_eq!(ran(&journal, &worked), Ok(()));
        assert_eq!(ran(&journal, &worked), Ok(()));
        assert_eq!(*worked.lock().unwrap(), ["orders/o-1/start/charge-1/1"]);
        assert_eq!(journal.steps(), ["charge-1/1"]);
    }

    #[test]
    fn a_step_told_to_stop_does_no_work_and_the_next_does() {
        let (journal, worked) = (Arc::new(FakeJournal::default()), Arc::default());
        journal.stop_next(StopError::lost());
        assert_eq!(ran(&journal, &worked), Err(StopError::lost()));
        assert_eq!(*worked.lock().unwrap(), Vec::<String>::new());
        assert_eq!(journal.steps(), Vec::<String>::new());
        assert_eq!(ran(&journal, &worked), Ok(()));
        assert_eq!(worked.lock().unwrap().len(), 1);
    }

    #[test]
    fn what_is_told_of_an_instance_is_kept_unless_the_test_stops_it() {
        let journal = FakeJournal::default();
        let note = |said: &str| finished(Journal::note(&journal, "stopped", said));
        assert_eq!(note("it ended"), Ok(()));
        journal.stop_next(StopError::lost());
        assert_eq!(note("it ended again"), Err(StopError::lost()));
        let told = ("stopped".to_owned(), "it ended".to_owned());
        assert_eq!(journal.noted(), [told]);
    }

    #[test]
    fn a_wait_for_another_version_lasts_whether_or_not_sleeps_do() {
        let journal = FakeJournal::default();
        let waits = Workflows::UNREAD;
        let unread = || finished(Journal::unread(&journal, "input", "it waits", waits));
        journal.stop_next(StopError::lost());
        assert_eq!(unread(), StopError::lost());
        assert_eq!(unread(), StopError::asleep(SystemTime::UNIX_EPOCH));
        let morning = SystemTime::UNIX_EPOCH + Duration::from_hours(6);
        journal.sleep_until(Some(morning));
        assert_eq!(unread(), StopError::asleep(morning));
        let noted = (
            "input/unread/1".to_owned(),
            "it waits, after pass 1".to_owned(),
        );
        assert_eq!(journal.noted(), [noted.clone(), noted]);
        let slept = ("input/unread/1/wait".to_owned(), Duration::from_mins(1));
        assert_eq!(journal.slept(), [slept.clone(), slept]);
    }

    #[test]
    fn a_sleep_is_over_at_once_unless_the_test_says_until_when_it_lasts() {
        let journal = FakeJournal::default();
        let (second, morning) = (Duration::from_secs(1), SystemTime::UNIX_EPOCH);
        let sleep = |step: &str| finished(Journal::sleep(&journal, step, second));
        assert_eq!(sleep("cool"), Ok(()));
        journal.sleep_until(Some(morning));
        let asleep = sleep("rest").unwrap_err();
        assert_eq!(
            (asleep.reason(), asleep.until()),
            (StopKind::Asleep, Some(morning))
        );
        journal.sleep_until(None);
        journal.stop_next(StopError::lost());
        assert_eq!(sleep("gone"), Err(StopError::lost()));
        assert_eq!(sleep("done"), Ok(()));
        let slept = ["cool", "rest", "done"].map(|step| (step.to_owned(), second));
        assert_eq!(journal.slept(), slept);
        assert_eq!(format!("{journal:?}"), "FakeJournal { held: .. }");
    }
}

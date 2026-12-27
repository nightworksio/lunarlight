//! The steps of a run of an instance, as its workflow takes them.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lunarlight_pace::Failure;
use lunarlight_port::Boxed;
use lunarlight_rand::{Random, draw};
use lunarlight_store::Record;

use crate::journal::{DynJournal, Work};
use crate::name::{InstanceId, WorkflowName, step};
use crate::stop::{Stop, StopKind};
use crate::tries::{Outcome, Tries};

/// The steps of one run of an instance: what a workflow does its work
/// through, so that the work survives a restart.
///
/// Each [`run`](Self::run) is a step whose value is recorded before the
/// next step is asked for, and each [`sleep`](Self::sleep) a wait that
/// is recorded as well. A run after a restart calls the workflow again
/// from its start: each step that was recorded answers its value at once
/// and does no work, and the first that was not does its work. So what a
/// workflow does outside its steps is done again on every run, and is to
/// answer the same each time: it reads its input and what its steps
/// answered, and asks for its steps in the same order, and nothing else.
///
/// A step is known by its name and by its turn among the steps of that
/// name, so a step asked for in a loop is a step of its own each time.
/// Two steps of one name are asked for one after the other, and never at
/// once: which of them would be the first could not be told on the next
/// run.
///
/// Its clones are the same steps.
#[derive(Clone)]
pub struct Steps {
    inner: Arc<Inner>,
}

/// What every clone of one run's steps shares.
struct Inner {
    workflow: WorkflowName,
    instance: InstanceId,
    journal: Box<dyn DynJournal + Send>,
    random: Box<dyn Random + Send>,
    /// How often it comes back to what it cannot read.
    unread: Tries,
    /// How many steps of each name were asked for so far.
    turns: Mutex<HashMap<String, u32>>,
}

/// The instance by its workflow and its id; its journal and its source of
/// draws show nothing.
impl fmt::Debug for Steps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Steps")
            .field("workflow", &self.inner.workflow)
            .field("instance", &self.inner.instance)
            .finish_non_exhaustive()
    }
}

/// One try of a step, as its work is handed it: the number of the try,
/// and a key no other try of any step of any instance has, which work that
/// must not be done twice is keyed by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    number: u32,
    key: String,
}

impl Attempt {
    /// The number of the try, the first being 1.
    #[must_use]
    pub const fn number(&self) -> u32 {
        self.number
    }

    /// The try's key: the workflow's name, the instance's id, the start
    /// of the instance its journal gives, the step's name and turn, and
    /// the try's number, each after a `/`.
    ///
    /// A try that stopped before it was recorded is made again, on its
    /// key, by the run that goes on from it: so a request a step sends
    /// carries the key as its `Idempotency-Key`, and a row it writes is
    /// written under it, and the work is done once whatever the runs. An
    /// instance forgotten and started again under its id is a start of its
    /// own, so none of its keys is one an earlier start's work was done
    /// under.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }
}

impl Steps {
    /// The steps of the instance `instance` of `workflow`, recorded in
    /// `journal`, each wait spread by a draw from `random`, coming back to what
    /// cannot be read as `unread` says.
    pub(crate) fn new(
        workflow: &WorkflowName,
        instance: &InstanceId,
        journal: impl DynJournal + Send + 'static,
        random: impl Random + Send + 'static,
        unread: Tries,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                workflow: workflow.clone(),
                instance: instance.clone(),
                journal: Box::new(journal),
                random: Box::new(random),
                unread,
                turns: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// The workflow the instance is of.
    #[must_use]
    pub fn workflow(&self) -> &WorkflowName {
        &self.inner.workflow
    }

    /// The instance's id.
    #[must_use]
    pub fn instance(&self) -> &InstanceId {
        &self.inner.instance
    }

    /// The key of the next step named `name`: its name and its turn among
    /// the steps of that name, the first being 1.
    fn next(&self, name: &str) -> Result<String, Stop> {
        step(name).map_err(Stop::misnamed)?;
        let mut turns = self
            .inner
            .turns
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let turn = turns.entry(name.to_owned()).or_insert(0);
        *turn = turn.saturating_add(1);
        Ok(format!("{name}-{turn}"))
    }

    /// Comes back to what `stop` says this version cannot read, `lacks` in
    /// words, kept at `at`: waits as often as the workflows say, each wait a
    /// sleep recorded under `at`, and answers the sleep's stop where the
    /// instance goes on later. A run after each wait begins anew, and one of a
    /// version that reads it never comes here. Once the last wait is over,
    /// `stop` stands, and fails the instance.
    ///
    /// No step's work is done again: what was recorded stays, and a try's
    /// key is the same on every pass.
    pub(crate) async fn unread(&self, at: &str, lacks: &str, stop: Stop) -> Stop {
        let (workflow, instance) = (self.workflow(), self.instance());
        let most = self.inner.unread.most();
        for before in 0..most.saturating_sub(1) {
            let pass = before.saturating_add(1);
            let key = format!("{at}/unread/{pass}");
            let said = format!(
                "the instance `{instance}` of `{workflow}` waits for a version that {lacks}, after pass {pass} of {most}"
            );
            if let Err(stopped) = self.inner.journal.note_boxed(&key, &said).await {
                return stopped;
            }
            let wait = self.inner.unread.backoff.wait(before, None);
            let slept = format!("{key}/wait");
            if let Err(stopped) = self.inner.journal.sleep_boxed(&slept, wait).await {
                return stopped;
            }
        }
        stop.given_up(most)
    }

    /// What the step `name`, whose key is `base`, `came` to; or what coming
    /// back to it comes to, where its record cannot be read.
    async fn read<T>(&self, name: &str, base: &str, came: Result<T, Stop>) -> Result<T, Stop> {
        match came {
            Err(stop) if stop.reason() == StopKind::Unreadable => {
                let lacks = format!("reads its step `{name}`");
                Err(self.unread(base, &lacks, stop).await)
            }
            came => came,
        }
    }

    /// The step `name`: the value `work` answered, recorded, or the one it
    /// answered on an earlier run.
    ///
    /// The work is tried as `tries` says, and each try is recorded as a
    /// step of its own: a try that failed in a way that may pass is
    /// followed by a sleep of its wait, which is recorded too, and then by
    /// the next try. A run after a restart replays the tries recorded, and
    /// a wait that is not over sleeps the rest of it.
    ///
    /// # Errors
    ///
    /// [`Stop`] where the run cannot go on past the step: its work failed
    /// for good, or its value cannot be written, as
    /// [`StopKind::Failed`](crate::StopKind::Failed) says; its value cannot be
    /// read back as `T`, asleep until a later pass, and
    /// [`StopKind::Unreadable`](crate::StopKind::Unreadable) on the last; its
    /// name is no step's; or as the journal stops, the instance asleep, lost or
    /// its record out of reach.
    pub async fn run<T, F, Fut>(&self, name: &str, tries: Tries, work: F) -> Result<T, Stop>
    where
        T: Record + Send + 'static,
        F: Fn(Attempt) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T, Failure>> + Send + 'static,
    {
        let base = self.next(name)?;
        let came = self.tried(name, &base, tries, work).await;
        self.read(name, &base, came).await
    }

    /// The step `name`, whose key is `base`, as [`run`](Self::run) says, where
    /// its record is read.
    async fn tried<T, F, Fut>(
        &self,
        name: &str,
        base: &str,
        tries: Tries,
        work: F,
    ) -> Result<T, Stop>
    where
        T: Record + Send + 'static,
        F: Fn(Attempt) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T, Failure>> + Send + 'static,
    {
        let work = Arc::new(work);
        let mut number = 1;
        loop {
            let key = format!("{base}/{number}");
            let (workflow, instance) = (&self.inner.workflow, &self.inner.instance);
            let start = self.inner.journal.start_erased();
            let attempt = Attempt {
                number,
                key: format!("{workflow}/{instance}/{start}/{key}"),
            };
            let (work, inner) = (Arc::clone(&work), Arc::clone(&self.inner));
            let begun = Work::new(move || -> Boxed<'static, Vec<u8>> {
                Box::pin(async move {
                    let outcome = match (*work)(attempt).await {
                        Ok(value) => value.to_bytes().map_or_else(
                            |unfit| Outcome::Spent(format!("its value cannot be written: {unfit}")),
                            Outcome::Done,
                        ),
                        Err(failure) => tries.decide(number, &failure, draw(&*inner.random)),
                    };
                    outcome.written()
                })
            });
            let recorded = self.inner.journal.record_boxed(&key, begun).await?;
            match Outcome::read(&recorded) {
                Some(Outcome::Done(value)) => {
                    return T::from_bytes(&value).map_err(|unfit| {
                        Stop::unreadable(format!("the value of the step `{name}`: {unfit}"))
                    });
                }
                Some(Outcome::Again(wait)) => {
                    let slept = format!("{key}/wait");
                    self.inner.journal.sleep_boxed(&slept, wait).await?;
                }
                Some(Outcome::Spent(reason)) => {
                    return Err(Stop::failed(format!("the step `{name}` failed: {reason}")));
                }
                None => {
                    let said =
                        format!("the record of the step `{name}` is not one this version writes");
                    return Err(Stop::unreadable(said));
                }
            }
            number = number
                .checked_add(1)
                .ok_or_else(|| Stop::failed(format!("the step `{name}` was tried too often")))?;
        }
    }

    /// The sleep `name`: answers once `wait` has passed since the run that
    /// first asked for it asked.
    ///
    /// # Errors
    ///
    /// [`Stop`] where its name is no step's, and as the journal stops: the
    /// instance asleep where its runner does not wait so long itself, which
    /// a later run goes on from once the wait is over.
    pub async fn sleep(&self, name: &str, wait: Duration) -> Result<(), Stop> {
        let key = self.next(name)?;
        let came = self.inner.journal.sleep_boxed(&key, wait).await;
        self.read(name, &key, came).await
    }
}

#[cfg(test)]
mod tests;

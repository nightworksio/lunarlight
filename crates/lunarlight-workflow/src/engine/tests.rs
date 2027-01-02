//! The engine over a key-value store in memory and a clock the test moves:
//! an instance run to its end, a run that stopped going on at the first
//! step it did not record, a try that waits and a sleep, and a step that
//! fails its instance; the lease that has one runner run an instance is in
//! `leases`, how an instance's end is written, taken back and forgotten in
//! `ends`, the steps a runner left behind in `left`, the index a pass finds
//! what is due by in `due`, what a record holds, and what is refused of one,
//! in `records`, a store whose largest value is near an instance's in `room`,
//! an instance another version of the application wrote in `unread`, and steps
//! asked for at once, and what a body makes of a stop, in `stops`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_rand::Undrawn;
use lunarlight_store::{Current, Stamped, StoreError};
use lunarlight_testkit::{
    FakeKv, FakeRandom, FalselyCurrent, LaggingKv, StoppedClock, answered, sendable,
};

use super::*;
use crate::WorkError;
use crate::steps::{Attempt, Steps};
use crate::workflow::{Flow, Workflow};
use crate::{STANDARD_TRIES, Tries};

mod due;
mod ends;
mod leases;
mod left;
mod records;
mod room;
mod stops;
mod unread;

/// How long a lease holds in these tests.
const LEASE: Duration = Duration::from_mins(1);

/// Three tries, thirty seconds apart, unspread.
const TRIES: Tries = Tries {
    attempts: 3,
    backoff: Backoff {
        first: Duration::from_secs(30),
        longest: Duration::from_mins(5),
        jitter: false,
    },
    ..STANDARD_TRIES
};

/// The store and the clock the runners of a test share.
#[derive(Clone)]
struct Shared {
    kv: Arc<FakeKv>,
    clock: StoppedClock,
}

impl Shared {
    fn new() -> Self {
        Self {
            kv: Arc::new(FakeKv::default()),
            clock: StoppedClock::default(),
        }
    }

    /// The runner `holder`, over the shared store and clock, its draws
    /// seeded by its name, so that two runners draw apart.
    fn engine(&self, holder: &str) -> Engine<Arc<FakeKv>, StoppedClock, FakeRandom> {
        let seed = holder.bytes().map(u64::from).sum();
        Engine::new(
            Arc::clone(&self.kv),
            self.clock.clone(),
            FakeRandom::seeded(seed),
            holder,
            LEASE,
        )
        .unwrap()
    }

    /// Each key kept, its parts joined by `|`, but for the names of the
    /// workflows, which stay, and the entries of what is due, which `due`
    /// tests.
    fn keys(&self) -> Vec<String> {
        let pairs = answered(self.kv.list(&[])).unwrap().unwrap();
        let keys = pairs.into_iter().map(|pair| pair.key.join("|"));
        let mut keys: Vec<String> = keys
            .filter(|key| !key.starts_with("lunarlight-workflow|_workflows|"))
            .filter(|key| !key.contains("|due|"))
            .collect();
        keys.sort();
        keys
    }
}

fn name() -> WorkflowName {
    WorkflowName::new("orders").unwrap()
}

fn id(text: &str) -> InstanceId {
    InstanceId::new(text).unwrap()
}

/// What the steps of the tests' workflow did: each step's work, in order.
type Log = Arc<Mutex<Vec<String>>>;

/// The work of a step that writes `what` and its try in `log`, and
/// answers `what`; it fails its first try as `first` says, where it says.
fn logged(
    log: &Log,
    what: &'static str,
    first: Option<fn() -> WorkError>,
) -> impl Fn(Attempt) -> std::future::Ready<Result<String, WorkError>> + Send + Sync + use<> {
    let log = Arc::clone(log);
    move |attempt: Attempt| {
        log.lock()
            .unwrap()
            .push(format!("{what} {}", attempt.number()));
        std::future::ready(match first {
            Some(failure) if attempt.number() == 1 => Err(failure()),
            _ => Ok(what.to_owned()),
        })
    }
}

/// The tests' workflow: `charge`, then a sleep of `nap` where it is not
/// zero, then `ship`, the charge failing its first try as `first` says.
fn workflows(log: &Log, nap: Duration, first: Option<fn() -> WorkError>) -> Workflows {
    let log = Arc::clone(log);
    let body = move |steps: Steps, _: String| {
        let log = Arc::clone(&log);
        async move {
            steps
                .run("charge", TRIES, logged(&log, "charge", first))
                .await?;
            if !nap.is_zero() {
                steps.sleep("nap", nap).await?;
            }
            steps.run("ship", TRIES, logged(&log, "ship", None)).await?;
            Ok(())
        }
    };
    Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap()
}

/// Starts the instance `of` with an input of no matter.
fn started(engine: &Engine<Arc<FakeKv>, StoppedClock, FakeRandom>, of: &str) -> Started {
    answered(engine.create(&name(), &id(of), b"input".to_vec()))
        .unwrap()
        .unwrap()
}

fn status(engine: &Engine<Arc<FakeKv>, StoppedClock, FakeRandom>, of: &str) -> Option<Status> {
    answered(engine.status(&name(), &id(of))).unwrap().unwrap()
}

/// Why a store is asked for that is `Current`: a charge that was recorded is
/// read as one that was not.
#[test]
fn over_a_store_that_lags_a_step_that_was_recorded_is_done_again() {
    for (late, charges) in [(0, 1), (1, 2)] {
        let (log, clock) = (Log::default(), StoppedClock::default());
        let kv = FalselyCurrent(LaggingKv::new(late));
        let random = FakeRandom::seeded(1);
        let engine = Engine::new(kv, clock.clone(), random, "a", LEASE).unwrap();
        answered(engine.create(&name(), &id("o-1"), Vec::new()))
            .unwrap()
            .unwrap();
        let workflows = workflows(&log, Duration::from_mins(5), None);
        for _ in 0..8 {
            answered(engine.run(&workflows, &name(), &id("o-1")))
                .unwrap()
                .unwrap();
            clock.advance(Duration::from_mins(10));
        }
        let done = log.lock().unwrap().clone();
        let charged = done.iter().filter(|did| *did == "charge 1").count();
        assert_eq!(charged, charges, "{late}: {done:?}");
        assert!(done.contains(&"ship 1".to_owned()), "{late}: {done:?}");
    }
}

#[test]
fn an_instance_runs_to_its_end_each_step_once_and_is_let_go_of() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    assert_eq!(started(&engine, "o-1"), Started::Created);
    assert_eq!(status(&engine, "o-1"), Some(Status::Running));
    let workflows = workflows(&log, Duration::ZERO, None);
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(
        ran,
        Ran {
            done: 1,
            ..Ran::default()
        }
    );
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
    assert_eq!(status(&engine, "o-1"), Some(Status::Done));
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
    assert_eq!(started(&engine, "o-1"), Started::Already);
    let again = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!((again, log.lock().unwrap().len()), (Ran::default(), 2));
}

#[test]
fn an_instance_of_a_workflow_the_application_has_not_waits_for_a_version_that_has_it() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    started(&engine, "o-2");
    let told = Mutex::new(Vec::new());
    let say = |said: &str| told.lock().unwrap().push(said.to_owned());
    let without = || answered(engine.run_due_saying(&Workflows::new(), &say)).unwrap();
    // It is told of at the first pass, and then once an hour.
    let said = "2 due of workflows that only an application which has them runs: `orders` 2; this one has none";
    assert_eq!(without(), Ok(Ran::default()));
    assert_eq!(*told.lock().unwrap(), [said]);
    shared.clock.advance(Duration::from_mins(59));
    assert_eq!(without(), Ok(Ran::default()));
    assert_eq!(told.lock().unwrap().len(), 1);
    shared.clock.advance(Duration::from_mins(1));
    assert_eq!(without(), Ok(Ran::default()));
    assert_eq!(*told.lock().unwrap(), [said, said]);
    assert_eq!(status(&engine, "o-1"), Some(Status::Running));
    let workflows = workflows(&log, Duration::ZERO, None);
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(ran.done, 2);
    // One that came to its end is due no more, and is not told of.
    shared.clock.advance(Duration::from_hours(1));
    assert_eq!(without(), Ok(Ran::default()));
    assert_eq!(told.lock().unwrap().len(), 2);
}

#[test]
fn an_instance_started_twice_under_one_id_runs_once_with_its_first_input() {
    let shared = Shared::new();
    let engine = shared.engine("a");
    assert_eq!(started(&engine, "o-1"), Started::Created);
    let second = answered(engine.create(&name(), &id("o-1"), b"other".to_vec())).unwrap();
    assert_eq!(second, Ok(Started::Already));
    let found = answered(shared.kv.get(&key("orders", "instances", "o-1")))
        .unwrap()
        .unwrap();
    assert_eq!(Kept::read(&found.unwrap().value).unwrap().input, b"input");
    assert_eq!(status(&engine, "o-2"), None);
}

#[test]
fn a_start_while_its_instance_comes_to_its_end_does_not_start_it_again() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    // The runner of `o-1` marks it done and lets its record go where a
    // second start reads whether it is done before it writes.
    let finished = |kv: &FakeKv| {
        let done = key("orders", "done", "o-1");
        answered(kv.set_if(&done, b"0".to_vec(), None))
            .unwrap()
            .unwrap();
        let at = key("orders", "instances", "o-1");
        let found = kept_at(kv, &at).unwrap();
        assert!(
            answered(kv.delete_if(&at, found.versionstamp))
                .unwrap()
                .unwrap()
        );
    };
    let engine = Meddling::new(&shared.kv, "done", finished).engine(&shared.clock);
    let again = answered(engine.create(&name(), &id("o-1"), b"other".to_vec())).unwrap();
    assert_eq!(again, Ok(Started::Already));
    // The record it found is the first start's, which runs once.
    let plain = shared.engine("a");
    let pass = answered(plain.run_due(&workflows(&log, Duration::ZERO, None))).unwrap();
    assert_eq!(pass.map(|ran| ran.done), Ok(1));
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

#[test]
fn a_record_written_once_its_instance_came_to_its_end_is_let_go_of_and_not_run() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    let done = key("orders", "done", "o-1");
    answered(shared.kv.set_if(&done, b"0".to_vec(), None))
        .unwrap()
        .unwrap();
    let kept = Kept {
        failed: None,
        wake: 0,
        start: String::from("s"),
        unread: None,
        input: b"input".to_vec(),
    };
    let at = key("orders", "instances", "o-1");
    answered(shared.kv.set_if(&at, kept.written(), None))
        .unwrap()
        .unwrap();
    let workflows = workflows(&log, Duration::ZERO, None);
    let came = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Idle));
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
    assert_eq!(started(&engine, "o-1"), Started::Already);
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
}

#[test]
fn a_record_beside_its_own_failure_goes_and_leaves_the_steps_the_failure_keeps() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    let record = |start: &str, failed: Option<&str>| Kept {
        failed: failed.map(str::to_owned),
        wake: 0,
        start: start.to_owned(),
        unread: None,
        input: b"input".to_vec(),
    };
    let write = |at: Vec<String>, value: Vec<u8>| {
        answered(shared.kv.set_if(&at, value, None))
            .unwrap()
            .unwrap();
    };
    let step = |start: &str| {
        let mut at = steps("orders", "o-1", start);
        at.push(String::from("charge"));
        at
    };
    let workflows = workflows(&log, Duration::ZERO, None);
    // A runner wrote the failure of start `s` and stopped before it let
    // go of the record: the steps are the failure's.
    write(
        key("orders", "failed", "o-1"),
        record("s", Some("refused")).written(),
    );
    write(
        key("orders", "instances", "o-1"),
        record("s", None).written(),
    );
    write(step("s"), b"1".to_vec());
    let came = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Idle));
    assert_eq!(
        shared.keys(),
        [
            "lunarlight-workflow|orders|failed|o-1",
            "lunarlight-workflow|orders|steps|o-1|s|charge"
        ]
    );
    // A record of another start beside the failure goes with its steps.
    write(
        key("orders", "instances", "o-1"),
        record("t", None).written(),
    );
    write(step("t"), b"1".to_vec());
    let came = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Idle));
    assert_eq!(
        shared.keys(),
        [
            "lunarlight-workflow|orders|failed|o-1",
            "lunarlight-workflow|orders|steps|o-1|s|charge"
        ]
    );
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn a_run_that_stopped_goes_on_at_the_first_step_it_did_not_record() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let workflows = workflows(&log, Duration::ZERO, None);
    // The store does not take the record of the charge: the work was done,
    // and is not known to have been.
    let failing = {
        let log = Arc::clone(&log);
        let kv = Arc::clone(&shared.kv);
        let body = move |steps: Steps, _: String| {
            let (log, kv) = (Arc::clone(&log), Arc::clone(&kv));
            async move {
                steps
                    .run("charge", TRIES, logged(&log, "charge", None))
                    .await?;
                kv.fail_next(StoreError::unavailable("the store went away"));
                steps.run("ship", TRIES, logged(&log, "ship", None)).await?;
                Ok(())
            }
        };
        Workflows::new()
            .with(Workflow::new(Flow::new(name()), body))
            .unwrap()
    };
    let stopped = answered(engine.run_due(&failing)).unwrap().unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unreached);
    assert_eq!(*log.lock().unwrap(), ["charge 1"]);
    assert_eq!(status(&engine, "o-1"), Some(Status::Running));
    // The lease was let go of, so the next pass runs it at once.
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(ran.done, 1);
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

#[test]
fn a_try_that_may_pass_sleeps_and_the_instance_goes_on_once_its_wait_is_over() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let busy: fn() -> WorkError = || WorkError::after("busy", Duration::from_secs(90));
    let workflows = workflows(&log, Duration::ZERO, Some(busy));
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(
        ran,
        Ran {
            asleep: 1,
            ..Ran::default()
        }
    );
    assert_eq!(status(&engine, "o-1"), Some(Status::Waiting));
    shared.clock.advance(Duration::from_secs(89));
    assert_eq!(
        answered(engine.run_due(&workflows)).unwrap().unwrap(),
        Ran::default()
    );
    shared.clock.advance(Duration::from_secs(1));
    assert_eq!(
        answered(engine.run_due(&workflows)).unwrap().unwrap().done,
        1
    );
    assert_eq!(*log.lock().unwrap(), ["charge 1", "charge 2", "ship 1"]);
}

#[test]
fn a_sleep_of_the_workflows_own_is_kept_across_runs() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let workflows = workflows(&log, Duration::from_hours(1), None);
    assert_eq!(
        answered(engine.run_due(&workflows))
            .unwrap()
            .unwrap()
            .asleep,
        1
    );
    shared.clock.advance(Duration::from_mins(59));
    let early = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(early, Ok(Came::Idle));
    shared.clock.advance(Duration::from_mins(1));
    let done = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(done, Ok(Came::Done));
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

#[test]
fn a_step_that_fails_for_good_fails_its_instance_which_keeps_why() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let refused: fn() -> WorkError = || WorkError::never("the card was refused");
    let workflows = workflows(&log, Duration::ZERO, Some(refused));
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(
        ran,
        Ran {
            failed: 1,
            ..Ran::default()
        }
    );
    let Some(Status::Failed(reason)) = status(&engine, "o-1") else {
        panic!("the instance failed");
    };
    assert!(
        reason.as_str().ends_with("the card was refused"),
        "{reason}"
    );
    // It is kept apart from the instances a pass looks over, and its id is
    // taken until it is forgotten.
    let keys = shared.keys();
    assert_eq!(keys.len(), 2, "{keys:?}");
    assert_eq!(
        keys.first().unwrap(),
        "lunarlight-workflow|orders|failed|o-1"
    );
    let step = keys.last().unwrap();
    assert!(
        step.starts_with("lunarlight-workflow|orders|steps|o-1|"),
        "{step}"
    );
    assert!(step.ends_with("|charge-1/1"), "{step}");
    assert_eq!(started(&engine, "o-1"), Started::Already);
    assert_eq!(
        answered(engine.run_due(&workflows)).unwrap().unwrap(),
        Ran::default()
    );
    assert!(
        answered(engine.forget(&name(), &id("o-1")))
            .unwrap()
            .unwrap()
    );
    assert_eq!(shared.keys(), Vec::<String>::new());
    assert_eq!(started(&engine, "o-1"), Started::Created);
}

/// What another runner does to the store, once.
type Meddle = Box<dyn FnOnce(&FakeKv) + Send>;

/// A store that, once a key whose third part is `part` is first read, or
/// first written where it meddles on a write, does what `meddle` does, as
/// another runner would between that and what comes after it; or just
/// before it, where it meddles before.
struct Meddling {
    kv: Arc<FakeKv>,
    part: &'static str,
    on_write: bool,
    before: bool,
    meddle: Mutex<Option<Meddle>>,
}

impl Meddling {
    fn new(
        kv: &Arc<FakeKv>,
        part: &'static str,
        meddle: impl FnOnce(&FakeKv) + Send + 'static,
    ) -> Self {
        Self {
            kv: Arc::clone(kv),
            part,
            on_write: false,
            before: false,
            meddle: Mutex::new(Some(Box::new(meddle))),
        }
    }

    /// The same, meddling once a key whose third part is `part` is first
    /// written.
    fn on_write(mut self) -> Self {
        self.on_write = true;
        self
    }

    /// The same, meddling just before the key is read or written rather
    /// than after.
    fn before(mut self) -> Self {
        self.before = true;
        self
    }

    /// Does what it meddles with, once, where `key` is the one, `write` is
    /// what it meddles on and `before` when.
    fn touched(&self, key: &[String], write: bool, before: bool) {
        if write == self.on_write
            && before == self.before
            && key.get(2).is_some_and(|part| part == self.part)
            && let Some(meddle) = self.meddle.lock().unwrap().take()
        {
            meddle(&self.kv);
        }
    }

    /// The engine `a` over this store.
    fn engine(self, clock: &StoppedClock) -> Engine<Self, StoppedClock, FakeRandom> {
        Engine::new(self, clock.clone(), FakeRandom::seeded(1), "a", LEASE).unwrap()
    }
}

impl Current for Meddling {}

impl Kv for Meddling {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.touched(key, false, true);
        let found = self.kv.get(key).await?;
        self.touched(key, false, false);
        Ok(found)
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.touched(key, true, true);
        let written = self.kv.set_if(key, value, expected).await?;
        self.touched(key, true, false);
        Ok(written)
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        self.kv.list(prefix).await
    }
}

/// What `kv` keeps at `key`, at once.
fn kept_at(kv: &FakeKv, key: &[String]) -> Option<Stamped> {
    answered(kv.get(key)).unwrap().unwrap()
}

/// The tests' workflow, whose body comes to `came` at once, with no step.
fn at_once(came: fn() -> Result<(), StopError>) -> Workflows {
    let body = move |_: Steps, _: String| std::future::ready(came());
    Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap()
}

/// The store going away, as a test makes it go.
fn away() -> StoreError {
    StoreError::unavailable("the store went away")
}

//! The engine over a key-value store in memory and a clock the test moves:
//! an instance run to its end, a run that stopped going on at the first
//! step it did not record, a try that waits and a sleep, the lease that has
//! one runner run an instance, a lease lost while a step works, and an
//! instance whose runners kept stopping.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_rand::Undrawn;
use lunarlight_store::{Stamped, StoreError};
use lunarlight_testkit::{FakeClock, FakeKv, FakeRandom, answered, sendable};

use super::*;
use crate::Failure;
use crate::steps::{Attempt, Steps};
use crate::tries::Tries;
use crate::workflow::{Flow, Workflow};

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
    ..Tries::STANDARD
};

/// The store and the clock the runners of a test share.
#[derive(Clone)]
struct Shared {
    kv: Arc<FakeKv>,
    clock: FakeClock,
}

impl Shared {
    fn new() -> Self {
        Self {
            kv: Arc::new(FakeKv::default()),
            clock: FakeClock::default(),
        }
    }

    /// The runner `holder`, over the shared store and clock, its draws
    /// seeded by its name, so that two runners draw apart.
    fn engine(&self, holder: &str) -> Engine<Arc<FakeKv>, FakeClock, FakeRandom> {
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

    /// Each key kept, its parts joined by `|`.
    fn keys(&self) -> Vec<String> {
        let pairs = answered(self.kv.list(&[])).unwrap().unwrap();
        let mut keys: Vec<String> = pairs.into_iter().map(|pair| pair.key.join("|")).collect();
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
    first: Option<fn() -> Failure>,
) -> impl Fn(Attempt) -> std::future::Ready<Result<String, Failure>> + Send + Sync + 'static {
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
fn workflows(log: &Log, nap: Duration, first: Option<fn() -> Failure>) -> Workflows {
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
fn started(engine: &Engine<Arc<FakeKv>, FakeClock, FakeRandom>, of: &str) -> Started {
    answered(engine.create(&name(), &id(of), b"input".to_vec()))
        .unwrap()
        .unwrap()
}

fn status(engine: &Engine<Arc<FakeKv>, FakeClock, FakeRandom>, of: &str) -> Option<Status> {
    answered(engine.status(&name(), &id(of))).unwrap().unwrap()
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
    assert_eq!(shared.keys(), ["moth-workflow|orders|done|o-1"]);
    assert_eq!(started(&engine, "o-1"), Started::Already);
    let again = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!((again, log.lock().unwrap().len()), (Ran::default(), 2));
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
    assert_eq!(shared.keys(), ["moth-workflow|orders|done|o-1"]);
    assert_eq!(started(&engine, "o-1"), Started::Already);
    assert_eq!(shared.keys(), ["moth-workflow|orders|done|o-1"]);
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
    let busy: fn() -> Failure = || Failure::after("busy", Duration::from_secs(90));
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
    let refused: fn() -> Failure = || Failure::never("the card was refused");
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
    // It is kept apart from the instances a pass lists, and its id is
    // taken until it is forgotten.
    let keys = shared.keys();
    assert_eq!(keys.len(), 2, "{keys:?}");
    assert_eq!(keys.first().unwrap(), "moth-workflow|orders|failed|o-1");
    let step = keys.last().unwrap();
    assert!(
        step.starts_with("moth-workflow|orders|steps|o-1|"),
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

#[test]
fn an_instance_another_runner_holds_is_left_to_it() {
    let (shared, log) = (Shared::new(), Log::default());
    let (one, other) = (shared.engine("a"), shared.engine("b"));
    started(&one, "o-1");
    let held = answered(one.leases.lease("orders/o-1").take("a"))
        .unwrap()
        .unwrap();
    assert!(matches!(held, Taken::Held(_)));
    let workflows = workflows(&log, Duration::ZERO, None);
    let ran = answered(other.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(
        ran,
        Ran {
            elsewhere: 1,
            ..Ran::default()
        }
    );
    assert!(log.lock().unwrap().is_empty());
}

/// What another runner does to the store, once.
type Meddle = Box<dyn FnOnce(&FakeKv) + Send>;

/// A store that, once a key whose third part is `part` is first read, or
/// first written where it meddles on a write, does what `meddle` does, as
/// another runner would between that and what comes after it.
struct Meddling {
    kv: Arc<FakeKv>,
    part: &'static str,
    on_write: bool,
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
            meddle: Mutex::new(Some(Box::new(meddle))),
        }
    }

    /// The same, meddling once a key whose third part is `part` is first
    /// written.
    fn on_write(mut self) -> Self {
        self.on_write = true;
        self
    }

    /// Does what it meddles with, once, where `key` is the one and `write`
    /// is what it meddles on.
    fn touched(&self, key: &[String], write: bool) {
        if write == self.on_write
            && key.get(2).is_some_and(|part| part == self.part)
            && let Some(meddle) = self.meddle.lock().unwrap().take()
        {
            meddle(&self.kv);
        }
    }

    /// The engine `a` over this store.
    fn engine(self, clock: &FakeClock) -> Engine<Self, FakeClock, FakeRandom> {
        Engine::new(self, clock.clone(), FakeRandom::seeded(1), "a", LEASE).unwrap()
    }
}

impl Kv for Meddling {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let found = self.kv.get(key).await?;
        self.touched(key, false);
        Ok(found)
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let written = self.kv.set_if(key, value, expected).await?;
        self.touched(key, true);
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

#[test]
fn a_runner_that_finds_the_instance_changed_once_it_holds_the_lease_leaves_it() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    // Another runner writes the record again between the first read and
    // the take of the lease.
    let rewritten = |kv: &FakeKv| {
        let at = key("orders", "instances", "o-1");
        let found = kept_at(kv, &at).unwrap();
        let expected = Some(found.versionstamp);
        answered(kv.set_if(&at, found.value, expected))
            .unwrap()
            .unwrap();
    };
    let engine = Meddling::new(&shared.kv, "instances", rewritten).engine(&shared.clock);
    let workflows = workflows(&log, Duration::ZERO, None);
    let came = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Elsewhere));
    assert!(log.lock().unwrap().is_empty());
    // It let the lease go, so a run of the record as it is goes on at once.
    let came = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Done));
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

/// The start of the open instance `of`, as its record keeps it.
fn start_of(shared: &Shared, of: &str) -> String {
    let record = kept_at(&shared.kv, &key("orders", "instances", of)).unwrap();
    Kept::read(&record.value).unwrap().start
}

/// The tests' workflow of one step, the charge, whose work logs its try's
/// key, moves the clock past the lease, and does what `meanwhile` does.
fn slow(log: &Log, clock: &FakeClock, meanwhile: impl Fn() + Send + Sync + 'static) -> Workflows {
    let (log, clock, meanwhile) = (Arc::clone(log), clock.clone(), Arc::new(meanwhile));
    let body = move |steps: Steps, _: String| {
        let (log, clock, meanwhile) = (Arc::clone(&log), clock.clone(), Arc::clone(&meanwhile));
        async move {
            let charge = move |attempt: Attempt| {
                log.lock()
                    .unwrap()
                    .push(format!("charge {}", attempt.key()));
                clock.advance(LEASE);
                meanwhile();
                std::future::ready(Ok::<String, Failure>(String::new()))
            };
            steps.run("charge", TRIES, charge).await?;
            Ok(())
        }
    };
    Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap()
}

#[test]
fn a_step_that_outlasts_the_lease_is_recorded_where_nobody_took_it_over() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let slow = slow(&log, &shared.clock, || ());
    let start = start_of(&shared, "o-1");
    let came = answered(engine.run(&slow, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Done));
    let key = format!("charge orders/o-1/{start}/charge-1/1");
    assert_eq!(*log.lock().unwrap(), [key]);
    assert_eq!(shared.keys(), ["moth-workflow|orders|done|o-1"]);
}

#[test]
fn a_runner_whose_lease_was_taken_over_while_a_step_worked_records_nothing_and_another_goes_on() {
    let (shared, log) = (Shared::new(), Log::default());
    let (one, other) = (shared.engine("a"), shared.engine("b"));
    started(&one, "o-1");
    // The charge takes longer than the lease, and another runner takes the
    // lease over while it works.
    let taken = {
        let leases = Arc::clone(&one.leases);
        move || {
            let taken = answered(leases.lease("orders/o-1").take("b/0")).unwrap();
            assert!(matches!(taken, Ok(Taken::Held(_))));
        }
    };
    let slow = slow(&log, &shared.clock, taken);
    let start = start_of(&shared, "o-1");
    let lost = answered(one.run(&slow, &name(), &id("o-1"))).unwrap();
    assert_eq!(lost, Ok(Came::Elsewhere));
    assert_eq!(
        shared.keys(),
        [
            "moth-workflow|_leases|orders/o-1",
            "moth-workflow|orders|instances|o-1"
        ]
    );
    // Once that lease lapses, the other runner does the charge again,
    // under the same key: work done at least once is keyed by it.
    shared.clock.advance(LEASE);
    let workflows = workflows(&log, Duration::ZERO, None);
    assert_eq!(
        answered(other.run(&workflows, &name(), &id("o-1"))).unwrap(),
        Ok(Came::Done)
    );
    let key = format!("charge orders/o-1/{start}/charge-1/1");
    assert_eq!(*log.lock().unwrap(), [key.as_str(), "charge 1", "ship 1"]);
}

/// A future that is not ready the first time it is polled, and asks to be
/// polled again.
#[derive(Default)]
struct Yield(bool);

impl Future for Yield {
    type Output = ();

    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        if self.0 {
            return std::task::Poll::Ready(());
        }
        self.0 = true;
        context.waker().wake_by_ref();
        std::task::Poll::Pending
    }
}

/// A store whose every write waits a turn before it is made, as a store
/// over the network does, so that steps that run at once interleave.
struct Yielding(Arc<FakeKv>);

impl Kv for Yielding {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        Yield::default().await;
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

/// Both futures, polled in turn until each answers.
async fn both<A: Future, B: Future>(one: A, two: B) -> (A::Output, B::Output) {
    let (mut one, mut two) = (Box::pin(one), Box::pin(two));
    let (mut first, mut second) = (None, None);
    std::future::poll_fn(move |context| {
        if first.is_none()
            && let std::task::Poll::Ready(answer) = one.as_mut().poll(context)
        {
            first = Some(answer);
        }
        if second.is_none()
            && let std::task::Poll::Ready(answer) = two.as_mut().poll(context)
        {
            second = Some(answer);
        }
        match (first.take(), second.take()) {
            (Some(first), Some(second)) => std::task::Poll::Ready((first, second)),
            (one, two) => {
                (first, second) = (one, two);
                std::task::Poll::Pending
            }
        }
    })
    .await
}

#[test]
fn steps_that_run_at_once_renew_the_lease_in_turn_and_keep_it() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let yielding = Yielding(Arc::clone(&shared.kv));
    let random = FakeRandom::seeded(1);
    let engine = Engine::new(yielding, shared.clock.clone(), random, "a", LEASE).unwrap();
    let at_once = {
        let log = Arc::clone(&log);
        let body = move |steps: Steps, _: String| {
            let log = Arc::clone(&log);
            async move {
                let (charge, reserve) = both(
                    steps.run("charge", TRIES, logged(&log, "charge", None)),
                    steps.run("reserve", TRIES, logged(&log, "reserve", None)),
                )
                .await;
                charge?;
                reserve?;
                Ok(())
            }
        };
        Workflows::new()
            .with(Workflow::new(Flow::new(name()), body))
            .unwrap()
    };
    let (name, o_1) = (name(), id("o-1"));
    let mut run = Box::pin(engine.run(&at_once, &name, &o_1));
    let came = (0..100).find_map(|_| polled(&mut run));
    assert_eq!(came, Some(Ok(Came::Done)));
    let mut done = log.lock().unwrap().clone();
    done.sort();
    assert_eq!(done, ["charge 1", "reserve 1"]);
}

#[test]
fn a_runner_that_finds_a_step_recorded_by_another_goes_on_with_that_record() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    // Another runner records the charge while this one works on it.
    let raced = {
        let (log, kv) = (Arc::clone(&log), Arc::clone(&shared.kv));
        let body = move |steps: Steps, _: String| {
            let (log, kv) = (Arc::clone(&log), Arc::clone(&kv));
            async move {
                let charge = {
                    let log = Arc::clone(&log);
                    move |_: Attempt| {
                        log.lock().unwrap().push(String::from("charge"));
                        let record = kept_at(&kv, &key("orders", "instances", "o-1"));
                        let start = Kept::read(&record.unwrap().value).unwrap().start;
                        let at = [
                            super::steps("orders", "o-1", &start),
                            vec![String::from("charge-1/1")],
                        ]
                        .concat();
                        answered(kv.set_if(&at, b"dtheirs".to_vec(), None))
                            .unwrap()
                            .unwrap();
                        std::future::ready(Ok::<String, Failure>(String::from("ours")))
                    }
                };
                let charged: String = steps.run("charge", TRIES, charge).await?;
                log.lock().unwrap().push(format!("charged {charged}"));
                Ok(())
            }
        };
        Workflows::new()
            .with(Workflow::new(Flow::new(name()), body))
            .unwrap()
    };
    let came = answered(engine.run(&raced, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Done));
    assert_eq!(*log.lock().unwrap(), ["charge", "charged theirs"]);
}

#[test]
fn an_instance_whose_runners_kept_stopping_fails() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a").most_lapses(2);
    started(&engine, "o-1");
    for holder in ["x", "y"] {
        let lease = engine.leases.lease("orders/o-1");
        assert!(matches!(
            answered(lease.take(holder)).unwrap().unwrap(),
            Taken::Held(_)
        ));
        shared.clock.advance(LEASE);
    }
    let workflows = workflows(&log, Duration::ZERO, None);
    let came = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Failed));
    let Some(Status::Failed(reason)) = status(&engine, "o-1") else {
        panic!("the instance failed");
    };
    assert!(
        reason.as_str().contains("stopped 2 times in a row"),
        "{reason}"
    );
    assert!(log.lock().unwrap().is_empty());
}

/// Polls `run` once, and answers what it came to where it came to an end:
/// a run left under way, as by a runner still at work, or dropped, as by
/// one that stopped half way.
fn polled<T>(run: &mut std::pin::Pin<Box<impl Future<Output = T>>>) -> Option<T> {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match run.as_mut().poll(&mut context) {
        std::task::Poll::Ready(came) => Some(came),
        std::task::Poll::Pending => None,
    }
}

/// The tests' workflow whose charge, logged, never ends.
fn stuck(log: &Log) -> Workflows {
    let log = Arc::clone(log);
    let body = move |steps: Steps, _: String| {
        let log = Arc::clone(&log);
        async move {
            let charge = move |_: Attempt| {
                log.lock().unwrap().push(String::from("charge"));
                std::future::pending::<Result<String, Failure>>()
            };
            steps.run("charge", TRIES, charge).await?;
            Ok(())
        }
    };
    Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap()
}

#[test]
fn two_runs_of_one_engine_never_both_hold_an_instance() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let (stuck, name, o_1) = (stuck(&log), name(), id("o-1"));
    let mut first = Box::pin(engine.run(&stuck, &name, &o_1));
    assert!(polled(&mut first).is_none());
    let second = answered(engine.run(&stuck, &name, &o_1)).unwrap();
    assert_eq!(second, Ok(Came::Elsewhere));
    assert_eq!(*log.lock().unwrap(), ["charge"]);
}

#[test]
fn a_runner_that_stopped_and_started_again_under_its_name_counts_the_lapse() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a").most_lapses(2);
    started(&engine, "o-1");
    let (stuck, name, o_1) = (stuck(&log), name(), id("o-1"));
    for _ in 0..2 {
        // The runner stops half way through the charge.
        let mut stopped = Box::pin(engine.run(&stuck, &name, &o_1));
        assert!(polled(&mut stopped).is_none());
        drop(stopped);
        // Started again at once, it finds the lease of the run that
        // stopped another's, and waits for it to lapse.
        let again = answered(engine.run(&stuck, &name, &o_1)).unwrap();
        assert_eq!(again, Ok(Came::Elsewhere));
        shared.clock.advance(LEASE);
    }
    let workflows = workflows(&log, Duration::ZERO, None);
    let came = answered(engine.run(&workflows, &name, &o_1)).unwrap();
    assert_eq!(came, Ok(Came::Failed));
    assert_eq!(*log.lock().unwrap(), ["charge", "charge"]);
}

#[test]
fn a_run_that_cannot_be_named_runs_nothing() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let kv = Arc::clone(&shared.kv);
    let engine = Engine::new(kv, shared.clock.clone(), Undrawn, "a", LEASE).unwrap();
    let workflows = workflows(&log, Duration::ZERO, None);
    let stopped = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(stopped.unwrap_err().reason(), StopKind::Unreached);
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn an_instance_of_a_workflow_the_application_has_not_fails_when_it_is_run() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let unknown = answered(engine.run(&Workflows::new(), &name(), &id("o-1"))).unwrap();
    assert_eq!(unknown, Ok(Came::Failed));
    let missing = answered(engine.run(&workflows(&log, Duration::ZERO, None), &name(), &id("o-2")));
    assert_eq!(missing.unwrap(), Ok(Came::Idle));
}

#[test]
fn a_store_that_does_not_answer_fails_the_pass_and_runs_the_others() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let workflows = workflows(&log, Duration::ZERO, None);
    shared
        .kv
        .fail_next(StoreError::unavailable("the store went away"));
    let stopped = answered(engine.run_due(&workflows)).unwrap().unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unreached);
    shared
        .kv
        .fail_next(StoreError::unavailable("the store went away"));
    let created = answered(engine.create(&name(), &id("o-2"), Vec::new())).unwrap();
    assert_eq!(created.unwrap_err().kind(), "unreached");
    shared
        .kv
        .fail_next(StoreError::unavailable("the store went away"));
    assert!(
        answered(engine.status(&name(), &id("o-1")))
            .unwrap()
            .is_err()
    );
    assert_eq!(
        answered(engine.run_due(&workflows)).unwrap().unwrap().done,
        1
    );
}

#[test]
fn a_value_at_an_instances_key_that_is_no_instance_is_left_alone() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    let at = key("orders", "instances", "o-1");
    answered(shared.kv.set_if(&at, b"something else".to_vec(), None))
        .unwrap()
        .unwrap();
    let workflows = workflows(&log, Duration::ZERO, None);
    // It is refused, and said to be, rather than run or let go of.
    let passed = answered(engine.run_due(&workflows)).unwrap();
    assert_eq!(passed.unwrap_err().reason(), StopKind::Unreadable);
    let came = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came.unwrap_err().reason(), StopKind::Unreadable);
    let status = answered(engine.status(&name(), &id("o-1"))).unwrap();
    assert_eq!(status.unwrap_err().kind(), "unreached");
    assert!(
        !answered(engine.forget(&name(), &id("o-1")))
            .unwrap()
            .unwrap()
    );
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(kept_at(&shared.kv, &at).unwrap().value, b"something else");
}

#[test]
fn an_instance_still_open_is_not_forgotten() {
    let shared = Shared::new();
    let engine = shared.engine("a");
    started(&engine, "o-1");
    assert!(
        !answered(engine.forget(&name(), &id("o-1")))
            .unwrap()
            .unwrap()
    );
    assert!(
        !answered(engine.forget(&name(), &id("o-2")))
            .unwrap()
            .unwrap()
    );
    assert_eq!(status(&engine, "o-1"), Some(Status::Running));
}

#[test]
fn forgetting_an_instance_does_not_let_go_of_one_started_meanwhile() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let workflows = workflows(&log, Duration::ZERO, None);
    assert_eq!(
        answered(engine.run_due(&workflows)).unwrap().unwrap().done,
        1
    );
    // Once this forgetting read that `o-1` is under way no more, another
    // forgets it and it is started again.
    let again = |kv: &FakeKv| {
        let done = key("orders", "done", "o-1");
        let mark = kept_at(kv, &done).unwrap();
        assert!(
            answered(kv.delete_if(&done, mark.versionstamp))
                .unwrap()
                .unwrap()
        );
        let kept = Kept {
            failed: None,
            wake: 0,
            start: String::from("again"),
            input: b"again".to_vec(),
        };
        let at = key("orders", "instances", "o-1");
        answered(kv.set_if(&at, kept.written(), None))
            .unwrap()
            .unwrap();
    };
    let meddling = Meddling::new(&shared.kv, "instances", again).engine(&shared.clock);
    let forgot = answered(meddling.forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot, Ok(false));
    assert_eq!(status(&engine, "o-1"), Some(Status::Running));
}

#[test]
fn a_failed_instance_is_forgotten_at_the_versionstamp_it_was_read_at() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let refused: fn() -> Failure = || Failure::never("refused");
    let workflows = workflows(&log, Duration::ZERO, Some(refused));
    assert_eq!(
        answered(engine.run_due(&workflows))
            .unwrap()
            .unwrap()
            .failed,
        1
    );
    // A failed record written again after it is read is not deleted.
    let rewritten = |kv: &FakeKv| {
        let at = key("orders", "failed", "o-1");
        let found = kept_at(kv, &at).unwrap();
        let expected = Some(found.versionstamp);
        answered(kv.set_if(&at, found.value, expected))
            .unwrap()
            .unwrap();
    };
    let meddling = Meddling::new(&shared.kv, "failed", rewritten).engine(&shared.clock);
    let forgot = answered(meddling.forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot, Ok(false));
    assert!(matches!(status(&engine, "o-1"), Some(Status::Failed(_))));
    assert!(
        answered(engine.forget(&name(), &id("o-1")))
            .unwrap()
            .unwrap()
    );
    assert_eq!(shared.keys(), Vec::<String>::new());
}

/// The tests' instance `o-1`, started by the runner `a` and failed at its
/// charge, which it recorded.
fn failed_once(shared: &Shared, log: &Log) {
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let refused: fn() -> Failure = || Failure::never("refused");
    let workflows = workflows(log, Duration::ZERO, Some(refused));
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(ran.failed, 1);
}

#[test]
fn a_forgetting_that_comes_second_lets_go_of_no_step_of_the_start_after_it() {
    let (shared, log) = (Shared::new(), Log::default());
    failed_once(&shared, &log);
    // Once this forgetting read that `o-1` is open no more, another forgets
    // it, it is started again, and the new start records its charge and
    // sleeps.
    let (other, napping) = (
        shared.engine("b"),
        workflows(&log, Duration::from_hours(1), None),
    );
    let again = move |_: &FakeKv| {
        assert!(
            answered(other.forget(&name(), &id("o-1")))
                .unwrap()
                .unwrap()
        );
        let created = answered(other.create(&name(), &id("o-1"), b"again".to_vec())).unwrap();
        assert_eq!(created, Ok(Started::Created));
        let came = answered(other.run(&napping, &name(), &id("o-1"))).unwrap();
        assert_eq!(came, Ok(Came::Asleep));
    };
    let second = Meddling::new(&shared.kv, "instances", again).engine(&shared.clock);
    let forgot = answered(second.forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot, Ok(false));
    // The new start goes on from its own records.
    shared.clock.advance(Duration::from_hours(1));
    let napping = workflows(&log, Duration::from_hours(1), None);
    let came = answered(shared.engine("c").run(&napping, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Done));
    assert_eq!(*log.lock().unwrap(), ["charge 1", "charge 1", "ship 1"]);
}

#[test]
fn a_start_while_its_instance_is_forgotten_is_a_start_of_its_own() {
    let (shared, log) = (Shared::new(), Log::default());
    failed_once(&shared, &log);
    // While the forgetting lets go of the failed start's steps, the id is
    // started again.
    let (other, created) = (shared.engine("b"), Arc::new(Mutex::new(None)));
    let again = {
        let created = Arc::clone(&created);
        move |_: &FakeKv| {
            let started = answered(other.create(&name(), &id("o-1"), b"again".to_vec()));
            *created.lock().unwrap() = Some(started.unwrap());
        }
    };
    let forgetting = Meddling::new(&shared.kv, "steps", again).engine(&shared.clock);
    let forgot = answered(forgetting.forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot, Ok(true));
    assert_eq!(*created.lock().unwrap(), Some(Ok(Started::Created)));
    assert_eq!(status(&shared.engine("c"), "o-1"), Some(Status::Running));
    let workflows = workflows(&log, Duration::ZERO, None);
    let came = answered(shared.engine("c").run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Done));
    assert_eq!(*log.lock().unwrap(), ["charge 1", "charge 1", "ship 1"]);
}

/// Writes the open record of `o-1` again as it is, as another runner that
/// took the instance over does.
fn moved_on(kv: &FakeKv) {
    let at = key("orders", "instances", "o-1");
    let found = kept_at(kv, &at).unwrap();
    let expected = Some(found.versionstamp);
    answered(kv.set_if(&at, found.value, expected))
        .unwrap()
        .unwrap();
}

#[test]
fn a_runner_whose_record_moved_on_as_it_finished_takes_its_mark_back() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let finishing = Meddling::new(&shared.kv, "done", moved_on)
        .on_write()
        .engine(&shared.clock);
    let workflows = workflows(&log, Duration::ZERO, None);
    let came = answered(finishing.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Elsewhere));
    assert!(!shared.keys().iter().any(|key| key.contains("|done|")));
    assert_eq!(status(&shared.engine("b"), "o-1"), Some(Status::Running));
    // The runner that took the instance over ends it from its records.
    let came = answered(shared.engine("b").run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Done));
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

#[test]
fn a_runner_whose_record_moved_on_as_it_failed_takes_its_failure_back() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let failing = Meddling::new(&shared.kv, "failed", moved_on)
        .on_write()
        .engine(&shared.clock);
    let refused: fn() -> Failure = || Failure::never("refused");
    let workflows = workflows(&log, Duration::ZERO, Some(refused));
    let came = answered(failing.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Elsewhere));
    assert!(!shared.keys().iter().any(|key| key.contains("|failed|")));
    assert_eq!(status(&shared.engine("b"), "o-1"), Some(Status::Running));
    let came = answered(shared.engine("b").run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Failed));
}

/// Has the runner `b` take `o-1` over, once the lease of the runner it
/// meddles with lapsed, and run it with `first` as its charge's first try:
/// it finds what that runner wrote of the instance's end, and settles the
/// record beside it.
fn settled_by(
    shared: &Shared,
    log: &Log,
    first: Option<fn() -> Failure>,
) -> impl FnOnce(&FakeKv) + Send + 'static {
    let (shared, workflows) = (shared.clone(), workflows(log, Duration::ZERO, first));
    move |_: &FakeKv| {
        shared.clock.advance(Duration::from_secs(61));
        let came = answered(shared.engine("b").run(&workflows, &name(), &id("o-1"))).unwrap();
        assert_eq!(came, Ok(Came::Idle));
    }
}

#[test]
fn a_runner_whose_instance_another_settled_as_it_finished_keeps_its_mark() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let finishing = Meddling::new(&shared.kv, "done", settled_by(&shared, &log, None))
        .on_write()
        .engine(&shared.clock);
    let workflows = workflows(&log, Duration::ZERO, None);
    let came = answered(finishing.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Elsewhere));
    assert_eq!(shared.keys(), ["moth-workflow|orders|done|o-1"]);
    assert_eq!(status(&shared.engine("c"), "o-1"), Some(Status::Done));
    assert_eq!(started(&shared.engine("c"), "o-1"), Started::Already);
    let ran = answered(shared.engine("c").run_due(&workflows)).unwrap();
    assert_eq!(ran, Ok(Ran::default()));
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

#[test]
fn a_runner_whose_instance_another_settled_as_it_failed_keeps_its_failure() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let refused: fn() -> Failure = || Failure::never("refused");
    let failing = Meddling::new(
        &shared.kv,
        "failed",
        settled_by(&shared, &log, Some(refused)),
    )
    .on_write()
    .engine(&shared.clock);
    let workflows = workflows(&log, Duration::ZERO, Some(refused));
    let came = answered(failing.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Elsewhere));
    let keys = shared.keys();
    assert!(
        keys.contains(&String::from("moth-workflow|orders|failed|o-1")),
        "{keys:?}"
    );
    assert!(
        !keys.iter().any(|key| key.contains("|instances|")),
        "{keys:?}"
    );
    let status = status(&shared.engine("c"), "o-1");
    assert!(matches!(status, Some(Status::Failed(_))), "{status:?}");
    // Its steps go with its failed record, and nothing is left of it.
    let forgot = answered(shared.engine("c").forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot, Ok(true));
    assert_eq!(shared.keys(), Vec::<String>::new());
    assert_eq!(*log.lock().unwrap(), ["charge 1"]);
}

#[test]
fn a_runner_that_stopped_once_it_marked_its_instance_done_leaves_the_next_to_let_its_steps_go() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let napping = workflows(&log, Duration::from_hours(1), None);
    let came = answered(engine.run(&napping, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Asleep));
    // A runner marks it done, and stops before it deletes anything.
    let record = kept_at(&shared.kv, &key("orders", "instances", "o-1")).unwrap();
    let start = Kept::read(&record.value).unwrap().start;
    let done = key("orders", "done", "o-1");
    answered(shared.kv.set_if(&done, start.into_bytes(), None))
        .unwrap()
        .unwrap();
    shared.clock.advance(Duration::from_hours(1));
    let came = answered(engine.run(&napping, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Idle));
    assert_eq!(shared.keys(), ["moth-workflow|orders|done|o-1"]);
    assert_eq!(*log.lock().unwrap(), ["charge 1"]);
}

#[test]
fn an_instance_forgotten_and_started_again_keys_its_work_afresh() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    // The charge logs its try's key, and is refused.
    let keyed = {
        let log = Arc::clone(&log);
        let body = move |steps: Steps, _: String| {
            let log = Arc::clone(&log);
            async move {
                let charge = move |attempt: Attempt| {
                    log.lock().unwrap().push(attempt.key().to_owned());
                    std::future::ready(Err::<String, Failure>(Failure::never("refused")))
                };
                steps.run("charge", TRIES, charge).await?;
                Ok(())
            }
        };
        Workflows::new()
            .with(Workflow::new(Flow::new(name()), body))
            .unwrap()
    };
    for _ in 0..2 {
        started(&engine, "o-1");
        let came = answered(engine.run(&keyed, &name(), &id("o-1"))).unwrap();
        assert_eq!(came, Ok(Came::Failed));
        assert!(
            answered(engine.forget(&name(), &id("o-1")))
                .unwrap()
                .unwrap()
        );
    }
    let keys = log.lock().unwrap().clone();
    assert_eq!(keys.len(), 2);
    assert_ne!(keys.first(), keys.last());
    for key in &keys {
        assert!(key.starts_with("orders/o-1/"), "{key}");
        assert!(key.ends_with("/charge-1/1"), "{key}");
    }
}

#[test]
fn a_record_keeps_its_input_whole_and_its_reason_on_one_line() {
    let kept = Kept {
        failed: Some(String::from("first\nsecond")),
        wake: -5,
        start: String::from("0123456789abcdef"),
        input: b"line\nfeed".to_vec(),
    };
    let read = Kept::read(&kept.written()).unwrap();
    assert_eq!(read.failed.as_deref(), Some("first second"));
    assert_eq!((read.wake, read.input.as_slice()), (-5, &b"line\nfeed"[..]));
    assert_eq!(read.start, kept.start);
    for record in [
        &b"lunarlight-workflow 1\nopen\n0\ns\n\n"[..],
        b"lunarlight-workflow 3\nopen\n0\ns\n\n",
        b"lunarlight-workflow 2\nshut\n0\ns\n\n",
        b"lunarlight-workflow 2\nopen\n0\ns\n",
    ] {
        assert_eq!(Kept::read(record), None);
    }
    assert_eq!(instant(-1), UNIX_EPOCH);
    assert_eq!(millis(instant(1500)), 1500);
}

#[test]
fn a_record_an_earlier_version_wrote_is_refused_rather_than_misread() {
    let (shared, log) = (Shared::new(), Log::default());
    // The first version's record, which kept no start: its mark, its
    // state, its instant, its reason and its input, which holds a line,
    // and would be read as a start, a reason and an input of its own.
    let earlier = b"lunarlight-workflow 1\nopen\n0\n\nin\nput".to_vec();
    assert_eq!(Kept::read(&earlier), None);
    let at = key("orders", "instances", "o-1");
    answered(shared.kv.set_if(&at, earlier, None))
        .unwrap()
        .unwrap();
    let engine = shared.engine("a");
    let workflows = workflows(&log, Duration::ZERO, None);
    let refused = answered(engine.run(&workflows, &name(), &id("o-1")))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.reason(), StopKind::Unreadable);
    assert_eq!(
        refused.said(),
        "the instance's record is not one this version writes"
    );
    let passed = answered(engine.run_due(&workflows)).unwrap();
    assert_eq!(
        passed.map_err(|stop| stop.reason()),
        Err(StopKind::Unreadable)
    );
    let status = answered(engine.status(&name(), &id("o-1"))).unwrap();
    assert_eq!(
        status.unwrap_err().said(),
        "the instance's record is not one this version writes"
    );
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(shared.keys(), ["moth-workflow|orders|instances|o-1"]);
}

#[test]
fn what_came_of_a_run_has_its_name_and_the_engine_shows_no_store() {
    let names: Vec<&str> = [
        Came::Done,
        Came::Asleep,
        Came::Failed,
        Came::Elsewhere,
        Came::Idle,
    ]
    .into_iter()
    .map(Came::name)
    .collect();
    assert_eq!(names, ["done", "asleep", "failed", "elsewhere", "idle"]);
    let engine = Shared::new().engine("a");
    let shown = format!("{:?}", engine.clone());
    assert!(shown.starts_with(r#"Engine { holder: "a", "#), "{shown}");
    assert!(
        Engine::new(
            FakeKv::default(),
            FakeClock::default(),
            Undrawn,
            "a",
            Duration::ZERO
        )
        .is_err()
    );
    let workflows = Workflows::new();
    drop(sendable(engine.run_due(&workflows)));
}

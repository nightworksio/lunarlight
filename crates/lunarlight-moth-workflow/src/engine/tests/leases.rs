//! The lease that has one runner run an instance: a runner that finds it
//! held or the instance changed, a step that outlasts it or whose lease
//! is taken over, steps that renew it at once, runners that kept stopping,
//! and runs of one engine, each under a name of its own.

use super::*;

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
fn a_lease_kept_as_something_else_stops_the_run_and_runs_nothing() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let lease = engine.leases.lease("orders/o-1");
    let Taken::Held(held) = answered(lease.take("x")).unwrap().unwrap() else {
        panic!("a lease nobody holds is taken");
    };
    answered(lease.release(held)).unwrap().unwrap();
    let at = ["moth-workflow", "_leases", "orders/o-1"].map(str::to_owned);
    answered(shared.kv.set_if(&at, b"something else".to_vec(), None))
        .unwrap()
        .unwrap();
    let workflows = workflows(&log, Duration::ZERO, None);
    let stopped = answered(engine.run(&workflows, &name(), &id("o-1")))
        .unwrap()
        .unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unreached);
    assert_eq!(
        stopped.said(),
        "the instance's lease is kept where something other than a lease is"
    );
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(status(&engine, "o-1"), Some(Status::Running));
}

#[test]
fn a_store_that_fails_as_the_lease_is_renewed_after_the_run_stops_it_with_the_instance_open() {
    let shared = Shared::new();
    started(&shared.engine("a"), "o-1");
    // The last read before the run is of the failed record; the next call
    // is the lease's renewal once the body came to its end.
    let failing = |kv: &FakeKv| kv.fail_next(away());
    let engine = Meddling::new(&shared.kv, "failed", failing).engine(&shared.clock);
    let done = at_once(|| Ok(()));
    let stopped = answered(engine.run(&done, &name(), &id("o-1")))
        .unwrap()
        .unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unreached);
    assert_eq!(status(&shared.engine("a"), "o-1"), Some(Status::Running));
}

#[test]
fn a_body_that_says_its_lease_was_lost_leaves_the_instance_to_another() {
    let shared = Shared::new();
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let lost = at_once(|| Err(Stop::lost()));
    let came = answered(engine.run(&lost, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Elsewhere));
    assert_eq!(status(&engine, "o-1"), Some(Status::Running));
}

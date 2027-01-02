//! How an instance's end is written and let go of: a forgetting and a
//! start that race it, a runner whose record moved on or was settled by
//! another as it wrote its end, and an instance forgotten and started
//! again.

use super::*;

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
            unread: None,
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
    let refused: fn() -> WorkError = || WorkError::never("refused");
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
    let refused: fn() -> WorkError = || WorkError::never("refused");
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
    let refused: fn() -> WorkError = || WorkError::never("refused");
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
    first: Option<fn() -> WorkError>,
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
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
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
    let refused: fn() -> WorkError = || WorkError::never("refused");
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
        keys.contains(&String::from("lunarlight-workflow|orders|failed|o-1")),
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
fn a_runner_that_finds_another_start_where_its_settled_record_was_keeps_its_mark() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    // Once `b` settled the instance, a start under its id writes its
    // record, and has yet to read the mark.
    let settled = settled_by(&shared, &log, None);
    let started_again = move |kv: &FakeKv| {
        settled(kv);
        let kept = Kept {
            failed: None,
            wake: 0,
            start: String::from("another"),
            unread: None,
            input: b"input".to_vec(),
        };
        let at = key("orders", "instances", "o-1");
        answered(kv.set_if(&at, kept.written(), None))
            .unwrap()
            .unwrap();
    };
    let finishing = Meddling::new(&shared.kv, "done", started_again)
        .on_write()
        .engine(&shared.clock);
    let workflows = workflows(&log, Duration::ZERO, None);
    let came = answered(finishing.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Elsewhere));
    assert_eq!(
        shared.keys(),
        [
            "lunarlight-workflow|orders|done|o-1",
            "lunarlight-workflow|orders|instances|o-1"
        ]
    );
    // The start's record beside the mark is let go of by the run that
    // finds it, and nothing is done again.
    let came = answered(shared.engine("c").run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Idle));
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
    assert_eq!(status(&shared.engine("c"), "o-1"), Some(Status::Done));
    assert_eq!(started(&shared.engine("c"), "o-1"), Started::Already);
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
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
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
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
                    std::future::ready(Err::<String, WorkError>(WorkError::never("refused")))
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

/// The record of the instance `o-1` of the start `s`, beside its mark of
/// having come to its end, as a start that read no mark leaves it.
fn open_beside_its_end(shared: &Shared) {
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
}

#[test]
fn a_pass_that_lets_go_of_a_record_beside_its_end_counts_nothing() {
    let (shared, log) = (Shared::new(), Log::default());
    open_beside_its_end(&shared);
    let workflows = workflows(&log, Duration::ZERO, None);
    let pass = answered(shared.engine("a").run_due(&workflows)).unwrap();
    assert_eq!(pass, Ok(Ran::default()));
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
}

#[test]
fn an_instance_with_a_record_open_beside_its_end_is_not_forgotten() {
    let shared = Shared::new();
    open_beside_its_end(&shared);
    let forgot = answered(shared.engine("a").forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot, Ok(false));
    assert_eq!(
        shared.keys(),
        [
            "lunarlight-workflow|orders|done|o-1",
            "lunarlight-workflow|orders|instances|o-1"
        ]
    );
}

#[test]
fn a_step_another_let_go_of_as_the_instance_is_forgotten_is_passed_over() {
    let (shared, log) = (Shared::new(), Log::default());
    failed_once(&shared, &log);
    // Another forgetting lets go of the steps between the list and the
    // reads of them.
    let gone = |kv: &FakeKv| {
        let prefix = ["lunarlight-workflow", "orders", "steps"].map(str::to_owned);
        for pair in answered(kv.list(&prefix)).unwrap().unwrap() {
            let found = kept_at(kv, &pair.key).unwrap();
            assert!(
                answered(kv.delete_if(&pair.key, found.versionstamp))
                    .unwrap()
                    .unwrap()
            );
        }
    };
    let engine = Meddling::new(&shared.kv, "steps", gone)
        .before()
        .engine(&shared.clock);
    let forgot = answered(engine.forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot, Ok(true));
    assert_eq!(shared.keys(), Vec::<String>::new());
}

#[test]
fn a_runner_whose_record_moved_on_as_it_slept_leaves_it_to_the_other() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let sleeping = Meddling::new(&shared.kv, "instances", moved_on)
        .on_write()
        .before()
        .engine(&shared.clock);
    let napping = workflows(&log, Duration::from_hours(1), None);
    let came = answered(sleeping.run(&napping, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Elsewhere));
    // It is due as the other wrote it, and not once this run's sleep is over.
    assert_eq!(status(&shared.engine("b"), "o-1"), Some(Status::Running));
}

#[test]
fn a_start_that_finds_its_instance_ended_as_it_is_written_lets_its_record_go() {
    let shared = Shared::new();
    // The mark of an end comes between this start's record and its reading of
    // the marks.
    let ended = |kv: &FakeKv| {
        let done = key("orders", "done", "o-1");
        let marked = answered(kv.set_if(&done, b"before".to_vec(), None)).unwrap();
        assert!(marked.unwrap().is_some());
    };
    let starting = Meddling::new(&shared.kv, "instances", ended)
        .on_write()
        .engine(&shared.clock);
    let (name, id) = (name(), id("o-1"));
    let created = starting.create(&name, &id, b"input".to_vec());
    assert_eq!(answered(created).unwrap(), Ok(Started::Already));
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
}

#[test]
fn a_record_beside_its_end_that_moved_on_is_left_with_its_steps() {
    let (shared, log) = (Shared::new(), Log::default());
    open_beside_its_end(&shared);
    let mut step = steps("orders", "o-1", "s");
    step.push("charge-1/1".to_owned());
    let put = answered(shared.kv.set_if(&step, b"d".to_vec(), None)).unwrap();
    assert!(put.unwrap().is_some());
    // Another writes the record once this run read the mark beside it.
    let settling = Meddling::new(&shared.kv, "done", moved_on).engine(&shared.clock);
    let workflows = workflows(&log, Duration::ZERO, None);
    let came = answered(settling.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Idle));
    assert!(kept_at(&shared.kv, &key("orders", "instances", "o-1")).is_some());
    assert!(kept_at(&shared.kv, &step).is_some());
    assert!(log.lock().unwrap().is_empty());
}

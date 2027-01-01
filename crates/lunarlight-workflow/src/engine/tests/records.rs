//! What a record is read as, and what is refused: an instance of no
//! workflow, a store that does not answer, a value that is no instance's,
//! a record of another layout, and the names of what a run came to.

use super::*;

#[test]
fn an_instance_of_a_workflow_the_application_has_not_waits_when_it_is_run() {
    let (shared, log) = (Shared::new(), Log::default());
    let engine = shared.engine("a");
    started(&engine, "o-1");
    let unknown = answered(engine.run(&Workflows::new(), &name(), &id("o-1"))).unwrap();
    assert_eq!(unknown, Ok(Came::Unread));
    assert_eq!(status(&engine, "o-1"), Some(Status::Waiting));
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
    assert_eq!(status(&engine, "o-1"), Some(Status::Done));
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
    started(&engine, "o-2");
    assert_eq!(
        answered(engine.run_due(&workflows)).unwrap().unwrap().done,
        1
    );
    // With no workflow to pass over, the names are the first thing it asks for.
    shared
        .kv
        .fail_next(StoreError::unavailable("the store went away"));
    let stopped = answered(engine.run_due(&Workflows::new())).unwrap();
    assert_eq!(stopped.unwrap_err().reason(), StopKind::Unreached);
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
fn a_record_keeps_its_input_whole_and_its_reason_on_one_line() {
    let kept = Kept {
        failed: Some(String::from("first\nsecond")),
        wake: -5,
        start: String::from("0123456789abcdef"),
        unread: None,
        input: b"line\nfeed".to_vec(),
    };
    let read = Kept::read(&kept.written()).unwrap();
    assert_eq!(read.failed.as_deref(), Some("first second"));
    assert_eq!((read.wake, read.input.as_slice()), (-5, &b"line\nfeed"[..]));
    assert_eq!(read.start, kept.start);
    // One a version could not read counts its passes, and is open.
    let unread = Kept {
        failed: None,
        unread: Some(Unread {
            passes: 3,
            until: -7,
        }),
        ..kept
    };
    assert!(
        unread
            .written()
            .starts_with(b"lunarlight-workflow 2\nunread 3 -7\n")
    );
    assert_eq!(Kept::read(&unread.written()), Some(unread));
    for record in [
        &b"lunarlight-workflow 1\nopen\n0\ns\n\n"[..],
        b"lunarlight-workflow 3\nopen\n0\ns\n\n",
        b"lunarlight-workflow 2\nshut\n0\ns\n\n",
        b"lunarlight-workflow 2\nunread\n0\ns\n\n",
        b"lunarlight-workflow 2\nunread 3\n0\ns\n\n",
        b"lunarlight-workflow 2\nunread x 3\n0\ns\n\n",
        b"lunarlight-workflow 2\nunread 3 x\n0\ns\n\n",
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
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|instances|o-1"]);
}

#[test]
fn what_came_of_a_run_has_its_name_and_the_engine_shows_no_store() {
    let names: Vec<&str> = [
        Came::Done,
        Came::Asleep,
        Came::Unread,
        Came::Failed,
        Came::Elsewhere,
        Came::Idle,
    ]
    .into_iter()
    .map(Came::name)
    .collect();
    assert_eq!(
        names,
        ["done", "asleep", "unread", "failed", "elsewhere", "idle"]
    );
    let engine = Shared::new().engine("a");
    let shown = format!("{:?}", engine.clone());
    assert!(shown.starts_with(r#"Engine { holder: "a", "#), "{shown}");
    assert!(
        Engine::new(
            FakeKv::default(),
            StoppedClock::default(),
            Undrawn,
            "a",
            Duration::ZERO
        )
        .is_err()
    );
    let workflows = Workflows::new();
    drop(sendable(engine.run_due(&workflows)));
}

#[test]
fn a_store_that_fails_as_the_end_s_mark_is_read_stops_the_run_and_lets_the_lease_go() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("a"), "o-1");
    let failing = |kv: &FakeKv| kv.fail_next(away());
    let engine = Meddling::new(&shared.kv, "done", failing)
        .before()
        .engine(&shared.clock);
    let workflows = workflows(&log, Duration::ZERO, None);
    let stopped = answered(engine.run(&workflows, &name(), &id("o-1")))
        .unwrap()
        .unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unreached);
    assert!(log.lock().unwrap().is_empty());
    // The lease was let go of, so the record is run at once.
    let came = answered(engine.run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(came, Ok(Came::Done));
}

#[test]
fn an_instance_that_cannot_be_given_a_start_is_not_created() {
    let shared = Shared::new();
    let kv = Arc::clone(&shared.kv);
    let engine = Engine::new(kv, shared.clock.clone(), Undrawn, "a", LEASE).unwrap();
    let refused = answered(engine.create(&name(), &id("o-1"), Vec::new()))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.reason(), crate::InstanceErrorKind::Unreached);
    assert!(
        refused
            .said()
            .starts_with("the instance's start could not be named: "),
        "{refused}"
    );
    assert_eq!(shared.keys(), Vec::<String>::new());
}

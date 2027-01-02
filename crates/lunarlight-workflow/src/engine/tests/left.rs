//! The steps of an instance that was let go of: those a runner left behind as
//! the store went away, and those a record still keeps.

use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_testkit::{KvCall, MeddledKv};

use super::*;

/// The engine `a` over the store of `shared`, which does not answer the first
/// letting go of a step.
fn leaving(shared: &Shared) -> Engine<MeddledKv<'static, Arc<FakeKv>>, StoppedClock, FakeRandom> {
    let was = AtomicBool::new(false);
    let store = MeddledKv::over(Arc::clone(&shared.kv)).before(move |_, call, key| {
        let of_a_step = key.get(2).is_some_and(|part| part == "steps");
        if call == KvCall::DeleteIf && of_a_step && !was.swap(true, Ordering::Relaxed) {
            return Err(away());
        }
        Ok(())
    });
    Engine::new(
        store,
        shared.clock.clone(),
        FakeRandom::seeded(1),
        "a",
        LEASE,
    )
    .unwrap()
}

/// How many steps are kept, and how many notes of them.
fn kept(shared: &Shared) -> (usize, usize) {
    let keys = shared.keys();
    let of = |part: &str| keys.iter().filter(|key| key.contains(part)).count();
    (of("|steps|"), of("|left|"))
}

/// Keeps `value` at `key`, where nothing is.
fn put(shared: &Shared, key: &[String], value: &[u8]) {
    let put = answered(shared.kv.set_if(key, value.to_vec(), None)).unwrap();
    assert!(put.unwrap().is_some());
}

/// The record of the start `start`, failed for `reason` or due in an hour.
fn record(start: &str, reason: Option<&str>) -> Vec<u8> {
    let kept = Kept {
        failed: reason.map(str::to_owned),
        wake: 3_600_000,
        start: start.to_owned(),
        unread: None,
        input: b"input".to_vec(),
    };
    kept.written()
}

#[test]
fn the_steps_of_an_instance_that_ended_are_let_go_of_by_the_next_pass() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("b"), "o-1");
    let workflows = workflows(&log, Duration::ZERO, None);
    let stopped = answered(leaving(&shared).run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(stopped.unwrap_err().reason(), StopKind::Unreached);
    assert_eq!(kept(&shared), (2, 1));
    let ran = answered(shared.engine("b").run_due(&workflows)).unwrap();
    assert_eq!(ran, Ok(Ran::default()));
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
    assert_eq!(*log.lock().unwrap(), ["charge 1", "ship 1"]);
}

#[test]
fn the_steps_of_an_instance_that_was_forgotten_are_let_go_of_by_the_next_pass() {
    let (shared, log) = (Shared::new(), Log::default());
    started(&shared.engine("b"), "o-1");
    let refused: fn() -> WorkError = || WorkError::never("refused");
    let workflows = workflows(&log, Duration::ZERO, Some(refused));
    let ran = answered(shared.engine("b").run_due(&workflows)).unwrap();
    assert_eq!(ran.unwrap().failed, 1);
    let forgot = answered(leaving(&shared).forget(&name(), &id("o-1"))).unwrap();
    assert_eq!(forgot.unwrap_err().kind(), "unreached");
    assert_eq!(kept(&shared), (1, 1));
    let ran = answered(shared.engine("b").run_due(&workflows)).unwrap();
    assert_eq!(ran, Ok(Ran::default()));
    assert_eq!(shared.keys(), Vec::<String>::new());
}

#[test]
fn the_steps_of_a_record_beside_its_end_are_let_go_of_by_the_next_pass() {
    let (shared, log) = (Shared::new(), Log::default());
    put(&shared, &key("orders", "done", "o-1"), b"s");
    put(
        &shared,
        &key("orders", "instances", "o-1"),
        &record("s", None),
    );
    let mut step = steps("orders", "o-1", "s");
    step.push("charge-1/1".to_owned());
    put(&shared, &step, b"1");
    shared.clock.advance(Duration::from_hours(1));
    let workflows = workflows(&log, Duration::ZERO, None);
    let stopped = answered(leaving(&shared).run(&workflows, &name(), &id("o-1"))).unwrap();
    assert_eq!(stopped.unwrap_err().reason(), StopKind::Unreached);
    assert_eq!(kept(&shared), (1, 1));
    answered(shared.engine("b").run_due(&workflows))
        .unwrap()
        .unwrap();
    assert_eq!(shared.keys(), ["lunarlight-workflow|orders|done|o-1"]);
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn a_note_of_steps_a_record_still_keeps_lets_none_of_them_go() {
    // Of a start that is open, of one that failed, of one whose record this
    // version does not read, and of a start before the one that is open.
    let cases = [
        ("instances", record("s", None), true),
        ("failed", record("s", Some("refused")), true),
        ("failed", b"something else".to_vec(), true),
        ("instances", record("t", None), false),
    ];
    for (at, value, is_kept) in cases {
        let (shared, log) = (Shared::new(), Log::default());
        put(&shared, &key("orders", at, "o-1"), &value);
        let mut step = steps("orders", "o-1", "s");
        step.push("charge-1/1".to_owned());
        put(&shared, &step, b"1");
        let note = ["lunarlight-workflow", "orders", "left", "o-1", "s"].map(str::to_owned);
        put(&shared, &note, b"1");
        // A key that is no note is passed over.
        put(&shared, &note[..4], b"1");
        let workflows = workflows(&log, Duration::ZERO, None);
        let ran = answered(shared.engine("a").run_due(&workflows)).unwrap();
        assert_eq!(ran, Ok(Ran::default()), "{at}");
        let left = if is_kept { (1, 2) } else { (0, 1) };
        assert_eq!(kept(&shared), left, "{at} {is_kept}");
    }
}

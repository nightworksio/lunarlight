//! A store whose largest value is near an instance's: an input that leaves no
//! room, a reason cut to what is left, and an instance started with none; and
//! a store that refuses a record and names no bound, or is out of reach for one
//! write, which refuses nothing.

use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_testkit::{KvCall, MeddledKv};

use super::*;

/// The largest value of the tests' store.
const MOST: usize = 2_000;

/// A store of values of at most [`MOST`] bytes, and its clock.
fn small() -> Shared {
    Shared {
        kv: Arc::new(FakeKv::keeping(MOST)),
        clock: StoppedClock::default(),
    }
}

/// An instance's record that failed for `reason`, or is open, with `input`.
fn kept(reason: Option<&str>, input: &[u8]) -> Kept {
    Kept {
        failed: reason.map(str::to_owned),
        wake: 0,
        start: String::from("s"),
        unread: None,
        input: input.to_vec(),
    }
}

/// The record kept at `failed` of the instance `of`.
fn failed(shared: &Shared, of: &str) -> (usize, Kept) {
    let value = kept_at(&shared.kv, &key("orders", "failed", of))
        .unwrap()
        .value;
    (value.len(), Kept::read(&value).unwrap())
}

#[test]
fn the_longest_lines_told_of_an_instance_leave_room_for_a_reason() {
    let longest = Kept {
        wake: i64::MIN,
        start: "0".repeat(16),
        unread: Some(Unread {
            passes: u32::MAX,
            until: i64::MIN,
        }),
        ..kept(None, b"")
    };
    assert_eq!(longest.written().len(), 100);
}

#[test]
fn an_input_that_leaves_no_room_starts_no_instance() {
    let shared = small();
    let engine = shared.engine("a");
    let create = |of: &str, length: usize| {
        answered(engine.create(&name(), &id(of), vec![b'x'; length])).unwrap()
    };
    let refused = create("o-1", MOST - ROOM + 1).unwrap_err();
    assert_eq!(refused.kind(), "unfit");
    assert!(
        refused.said().contains("larger than the 1488 bytes"),
        "{refused}"
    );
    let all = answered(shared.kv.list(&[])).unwrap().unwrap();
    assert_eq!(all, []);
    assert_eq!(create("o-1", MOST - ROOM), Ok(Started::Created));
    // One started before is there, whatever its input is by now.
    assert_eq!(create("o-1", MOST), Ok(Started::Already));
}

#[test]
fn an_id_that_is_taken_is_answered_so_whatever_its_record_holds() {
    for what in ["instances", "failed", "done"] {
        let shared = small();
        let engine = shared.engine("a");
        let other = b"another version's".to_vec();
        let (name, id, held) = (name(), id("o-1"), key("orders", what, "o-1"));
        let taken = shared.kv.set_if(&held, other, None);
        assert!(answered(taken).unwrap().unwrap().is_some());
        for length in [1, MOST] {
            let created = engine.create(&name, &id, vec![b'x'; length]);
            assert_eq!(answered(created).unwrap(), Ok(Started::Already), "{what}");
        }
    }
}

#[test]
fn a_step_whose_value_is_more_than_the_store_holds_is_done_once_and_fails_its_instance() {
    // A record is its value behind one byte.
    for (length, done) in [(MOST - 1, true), (MOST, false)] {
        let (shared, log) = (small(), Log::default());
        let engine = shared.engine("a");
        started(&engine, "o-1");
        let workflows = answering(&log, length);
        for _ in 0..3 {
            answered(engine.run_due(&workflows)).unwrap().unwrap();
            shared.clock.advance(Duration::from_hours(1));
        }
        assert_eq!(*log.lock().unwrap(), ["worked"], "{length}");
        match status(&engine, "o-1").unwrap() {
            Status::Failed(reason) => {
                assert!(!done);
                let said = "what it came to is 2001 bytes, more than the 2000 its store holds";
                assert!(reason.as_str().ends_with(said), "{reason}");
            }
            stood => assert_eq!((stood, done), (Status::Done, true)),
        }
    }
}

#[test]
fn a_reason_is_cut_to_what_the_store_has_left_beside_the_input() {
    let shared = small();
    let engine = shared.engine("a");
    let input = vec![b'x'; MOST - ROOM];
    let created = answered(engine.create(&name(), &id("o-1"), input.clone())).unwrap();
    assert_eq!(created, Ok(Started::Created));
    let workflows = at_once(|| Err(StopError::failed("busy ".repeat(1_000))));
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(ran.failed, 1);
    let (length, record) = failed(&shared, "o-1");
    assert_eq!((length, record.input), (MOST, input));
    let reason = record.failed.unwrap();
    assert!(reason.len() > 400, "{reason}");
    assert!(matches!(status(&engine, "o-1"), Some(Status::Failed(_))));
    let again = answered(engine.run_due(&workflows)).unwrap();
    assert_eq!(again, Ok(Ran::default()));
}

#[test]
fn an_instance_started_with_no_room_fails_once_and_keeps_why() {
    let shared = small();
    let engine = shared.engine("a");
    let room = MOST - kept(None, b"").written().len();
    let full = kept(None, &vec![b'x'; room]);
    let write = |key: Vec<String>, value: Vec<u8>| {
        let written = answered(shared.kv.set_if(&key, value, None)).unwrap();
        assert!(written.unwrap().is_some());
    };
    write(key("orders", "instances", "o-1"), full.written());
    write(entry("orders", "o-1", &full), b"1".to_vec());
    let workflows = at_once(|| Err(StopError::failed("refused")));
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(ran.failed, 1);
    let (_, record) = failed(&shared, "o-1");
    assert!(record.failed.unwrap().ends_with("refused"));
    assert_eq!(record.input, b"");
}

#[test]
fn a_reason_goes_from_its_end_and_an_input_only_where_no_reason_leaves_it_room() {
    let record = kept(Some("caf\u{e9}"), b"input");
    let whole = record.written().len();
    let read = |most: usize| {
        let read = Kept::read(&record.fitted(most)).unwrap();
        (read.failed.unwrap(), read.input)
    };
    let input = b"input".to_vec();
    assert_eq!(read(whole), ("caf\u{e9}".to_owned(), input.clone()));
    // A character of two bytes goes whole.
    assert_eq!(read(whole - 1), ("caf".to_owned(), input.clone()));
    assert_eq!(read(whole - 5), (String::new(), input));
    assert_eq!(read(whole - 6), ("caf\u{e9}".to_owned(), Vec::new()));
}

/// A store that refuses what its store beneath does, and names no bound.
struct Unnamed(Arc<FakeKv>);

impl Current for Unnamed {}

impl Kv for Unnamed {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.0.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.0.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.0.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<lunarlight_store::Pair>, StoreError> {
        self.0.list(prefix).await
    }
}

/// The engine `a` over `store` and the clock of `shared`.
fn over<K: Kv + Current + Send + 'static>(
    shared: &Shared,
    store: K,
) -> Engine<K, StoppedClock, FakeRandom> {
    Engine::new(
        store,
        shared.clock.clone(),
        FakeRandom::seeded(1),
        "a",
        LEASE,
    )
    .unwrap()
}

/// The store of `shared`, which refuses the first `times` writes of a key whose
/// third part is `part`.
fn refusing(shared: &Shared, part: &'static str, times: usize) -> MeddledKv<'static, Arc<FakeKv>> {
    failing(shared, part, times, StoreError::refused("not this"))
}

/// The same, which answers `error` to those writes.
fn failing(
    shared: &Shared,
    part: &'static str,
    times: usize,
    error: StoreError,
) -> MeddledKv<'static, Arc<FakeKv>> {
    let asked = AtomicUsize::new(0);
    MeddledKv::over(Arc::clone(&shared.kv)).before(move |_, call, key| {
        let of_it = call == KvCall::SetIf && key.get(2).is_some_and(|one| one == part);
        if of_it && asked.fetch_add(1, Ordering::Relaxed) < times {
            return Err(error.clone());
        }
        Ok(())
    })
}

/// A workflow of one step that writes `worked` in `log` and answers `length`
/// characters.
fn answering(log: &Log, length: usize) -> Workflows {
    let works = Arc::clone(log);
    let body = move |steps: Steps, _: String| {
        let works = Arc::clone(&works);
        async move {
            let work = move |_: Attempt| {
                works.lock().unwrap().push("worked".to_owned());
                std::future::ready(Ok::<_, WorkError>("x".repeat(length)))
            };
            steps.run("charge", TRIES, work).await.map(drop)
        }
    };
    Workflows::new()
        .with(Workflow::new(Flow::new(name()), body))
        .unwrap()
}

/// Why the instance `o-1` failed once `engine` made three passes of a workflow
/// whose step answers `length` characters, and was worked on once.
fn failed_of<K: Kv + Current + Send + 'static>(
    shared: &Shared,
    engine: &Engine<K, StoppedClock, FakeRandom>,
    length: usize,
) -> String {
    let log = Log::default();
    started(&shared.engine("b"), "o-1");
    let workflows = answering(&log, length);
    for _ in 0..3 {
        answered(engine.run_due(&workflows)).unwrap().unwrap();
        shared.clock.advance(Duration::from_hours(1));
    }
    assert_eq!(*log.lock().unwrap(), ["worked"]);
    let Some(Status::Failed(reason)) = status(&shared.engine("b"), "o-1") else {
        panic!("the instance failed");
    };
    reason.as_str().to_owned()
}

#[test]
fn a_step_whose_record_is_refused_is_done_once_where_the_store_names_no_bound() {
    let shared = small();
    let engine = over(&shared, Unnamed(Arc::clone(&shared.kv)));
    let reason = failed_of(&shared, &engine, MOST);
    let said = "what it came to is 2001 bytes, which its store refused: ";
    assert!(reason.contains(said), "{reason}");
}

#[test]
fn a_step_of_which_the_store_takes_no_record_fails_its_instance_in_the_same_run() {
    let shared = small();
    let engine = over(&shared, refusing(&shared, "steps", usize::MAX));
    let reason = failed_of(&shared, &engine, 1);
    let said = "what the step `charge-1/1` came to could not be recorded: ";
    assert!(reason.contains(said), "{reason}");
}

#[test]
fn a_store_out_of_reach_as_a_step_is_recorded_fails_no_step_and_a_later_pass_does_it() {
    let (shared, log) = (small(), Log::default());
    let engine = over(&shared, failing(&shared, "steps", 1, away()));
    started(&shared.engine("b"), "o-1");
    let workflows = answering(&log, 1);
    let stopped = answered(engine.run_due(&workflows)).unwrap().unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unreached);
    assert!(!shared.keys().iter().any(|key| key.contains("|steps|")));
    assert_eq!(status(&shared.engine("b"), "o-1"), Some(Status::Running));
    // Nothing says that the work was done, so it is done again.
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!((ran.done, ran.failed), (1, 0));
    assert_eq!(*log.lock().unwrap(), ["worked", "worked"]);
}

#[test]
fn a_store_out_of_reach_as_an_instance_fails_costs_it_neither_its_input_nor_its_reason() {
    let shared = small();
    let engine = over(&shared, failing(&shared, "failed", 1, away()));
    started(&shared.engine("b"), "o-1");
    let workflows = at_once(|| Err(StopError::failed("the card expired")));
    let stopped = answered(engine.run_due(&workflows)).unwrap().unwrap_err();
    assert_eq!(stopped.reason(), StopKind::Unreached);
    assert!(kept_at(&shared.kv, &key("orders", "failed", "o-1")).is_none());
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(ran.failed, 1);
    let (_, record) = failed(&shared, "o-1");
    assert_eq!(record.input, b"input");
    assert!(record.failed.unwrap().contains("the card expired"));
}

#[test]
fn a_failure_that_is_refused_is_kept_without_its_input_and_then_without_its_reason() {
    for (times, said) in [(1, true), (2, false)] {
        let shared = small();
        let engine = over(&shared, refusing(&shared, "failed", times));
        started(&shared.engine("b"), "o-1");
        let workflows = at_once(|| Err(StopError::failed("the card expired")));
        let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
        assert_eq!(ran.failed, 1, "{times}");
        let (_, record) = failed(&shared, "o-1");
        assert!(record.input.is_empty(), "{times}");
        let reason = record.failed.unwrap();
        assert_eq!(reason.contains("the card expired"), said, "{reason}");
        assert_eq!(reason.is_empty(), !said, "{reason}");
    }
}

#[test]
fn an_end_whose_mark_is_refused_is_marked_without_the_steps_it_names() {
    for (times, came) in [(0, true), (1, true), (2, false)] {
        let shared = small();
        started(&shared.engine("b"), "o-1");
        let record = kept_at(&shared.kv, &key("orders", "instances", "o-1")).unwrap();
        let start = Kept::read(&record.value).unwrap().start;
        let mut step = steps("orders", "o-1", &start);
        step.push("older-1/1".to_owned());
        let put = shared.kv.set_if(&step, b"d".to_vec(), None);
        assert!(answered(put).unwrap().unwrap().is_some());
        let engine = over(&shared, refusing(&shared, "done", times));
        let workflows = at_once(|| Ok(()));
        let ran = answered(engine.run_due(&workflows)).unwrap();
        assert_eq!(ran.is_ok(), came, "{times}");
        let marked = kept_at(&shared.kv, &key("orders", "done", "o-1"));
        let marked = marked.map(|kept| String::from_utf8(kept.value).unwrap());
        let wanted = [Some(format!("{start}\nolder-1")), Some(start), None];
        assert_eq!(marked, wanted[times], "{times}");
    }
}

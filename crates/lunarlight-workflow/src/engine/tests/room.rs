//! A store whose largest value is near an instance's: an input that leaves no
//! room, a reason cut to what is left, and an instance started with none.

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
    assert!(all.is_empty());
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
        let taken = shared.kv.set_if(&key("orders", what, "o-1"), other, None);
        assert!(answered(taken).unwrap().unwrap().is_some());
        for length in [1, MOST] {
            let created = engine.create(&name(), &id("o-1"), vec![b'x'; length]);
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
        let works = Arc::clone(&log);
        let body = move |steps: Steps, _: String| {
            let works = Arc::clone(&works);
            async move {
                let work = move |_: Attempt| {
                    works.lock().unwrap().push("worked".to_owned());
                    std::future::ready(Ok::<_, Failure>("x".repeat(length)))
                };
                steps.run("charge", TRIES, work).await.map(drop)
            }
        };
        let workflows = Workflows::new()
            .with(Workflow::new(Flow::new(name()), body))
            .unwrap();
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
    let workflows = at_once(|| Err(Stop::failed("busy ".repeat(1_000))));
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
    let workflows = at_once(|| Err(Stop::failed("refused")));
    let ran = answered(engine.run_due(&workflows)).unwrap().unwrap();
    assert_eq!(ran.failed, 1);
    let (_, record) = failed(&shared, "o-1");
    assert!(record.failed.unwrap().ends_with("refused"));
    assert!(record.input.is_empty());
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

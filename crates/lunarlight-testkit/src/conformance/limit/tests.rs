use super::*;
use crate::FakeKv;
use crate::conformance::flawed::{Flaw, Store};
use crate::testing::finished;

#[test]
fn limits_over_a_sound_store_pass_again_and_again() {
    let kv = FakeKv::default();
    for _ in 0..2 {
        assert_eq!(finished(limit_conformance().run(&kv)), Ok(()));
    }
    let interleaved = Store::new(None);
    assert_eq!(finished(limit_conformance().run(&interleaved)), Ok(()));
}

const LOST: &str = "the record kept changing: each of 6 tries, made one after the other without waiting, lost to another writer";
const BURST_CASE: &str = "a subject s burst goes and the next request is refused";
const FILLED: &str = "a bucket fills again by its rate";
const APART: &str = "each subject and each limit keeps a bucket of its own";
const CHAINED: &str = "a chain refused by a later limit gives back what it took";
const SWEPT: &str = "a full bucket is swept away";
const TAKEN: &str = "a bucket taken from while it is swept keeps its count";
const RACED: &str = "of isolates that ask at once no more go than the burst";
const COUNTED: &str = "a window lets what it holds through and starts again at the next";
const REFUSED: &str = "a window refuses the rest until it ends and says its first refusal once";
const WINDOW_RACED: &str = "of isolates that take a window at once no more go and one is first";
const MARKED: &str = "of isolates refused at once one marks the window first";
const ENDED: &str = "a window that ended is given nothing back";
const WINDOW_SWEPT: &str = "a window that ended is swept away";
const FIRST: &str = "other than one of the isolates refused at once was told it was first";

/// The cases `flaw` fails, in their order, each with the reason it fails.
fn fails(flaw: Flaw) -> Vec<(&'static str, &'static str)> {
    match flaw {
        Flaw::WritesBlindly => vec![
            (
                RACED,
                "other than the burst went of the isolates that asked at once",
            ),
            (
                WINDOW_RACED,
                "other than a window's count went of the isolates that asked at once",
            ),
            (MARKED, FIRST),
        ],
        Flaw::NeverMakes => [
            BURST_CASE,
            FILLED,
            APART,
            CHAINED,
            SWEPT,
            TAKEN,
            RACED,
            COUNTED,
            REFUSED,
            WINDOW_RACED,
            MARKED,
            ENDED,
            WINDOW_SWEPT,
        ]
        .map(|case| (case, LOST))
        .to_vec(),
        Flaw::NeverReplaces => vec![
            (BURST_CASE, LOST),
            (FILLED, LOST),
            (CHAINED, LOST),
            (TAKEN, LOST),
            (RACED, LOST),
            (COUNTED, LOST),
            (REFUSED, "a window's first refusal was not said to be"),
            (WINDOW_RACED, LOST),
            (MARKED, FIRST),
            (
                ENDED,
                "the store could not be reached: the other isolate could not take its turn",
            ),
            (WINDOW_SWEPT, LOST),
        ],
        Flaw::NeverDeletes => vec![(SWEPT, LOST), (WINDOW_SWEPT, LOST)],
        Flaw::DeletesBlindly => vec![(
            TAKEN,
            "a bucket swept as it was taken from lost what was taken",
        )],
        Flaw::LeavesItEmpty => vec![
            (
                SWEPT,
                "what the store holds is not a record of the type asked for: not a bucket as it is kept, an object of its full_at_ms alone",
            ),
            (
                WINDOW_SWEPT,
                "what the store holds is not a record of the type asked for: not a window as it is kept, an object of its start_ms, count and refused alone",
            ),
        ],
        Flaw::ListsNothing => vec![
            (SWEPT, "a full bucket was not swept"),
            (WINDOW_SWEPT, "other than the window that ended was swept"),
        ],
    }
}

/// Each flaw fails exactly the cases it is named with, and each for the
/// reason it is named with.
#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    for flaw in [
        Flaw::WritesBlindly,
        Flaw::NeverMakes,
        Flaw::NeverReplaces,
        Flaw::NeverDeletes,
        Flaw::DeletesBlindly,
        Flaw::LeavesItEmpty,
        Flaw::ListsNothing,
    ] {
        let fails = fails(flaw);
        let failures = finished(limit_conformance().run(&Store::new(Some(flaw)))).unwrap_err();
        let cases: Vec<&str> = fails.iter().map(|(case, _)| *case).collect();
        assert_eq!(failures.cases().collect::<Vec<_>>(), cases, "{flaw:?}");
        let told = failures.to_string();
        for (case, why) in fails {
            assert!(
                told.contains(&format!("\n- {case}: {why}")),
                "{flaw:?}: {told}"
            );
        }
    }
}

/// A store between two steps of an isolate hands every call on, and lets
/// the other isolate take its turn before the call it is due before alone.
#[test]
fn a_store_between_two_steps_hands_each_call_on() {
    let kv = FakeKv::default();
    let clock = StoppedClock::at(START);
    let other = Limiter::new(&kv, &clock, key(&["between"]));
    let limit = window("between");
    let between = Between {
        kv: &kv,
        calls: AtomicUsize::new(0),
        at: 2,
        took: AtomicBool::new(false),
        other: &other,
        limit: &limit,
    };
    let held = key(&["between", "held"]);
    let stamp = finished(between.set_if(&held, b"1".to_vec(), None))
        .unwrap()
        .unwrap();
    let listed = finished(between.list(&key(&["between"]))).unwrap();
    assert_eq!(
        listed.iter().map(|pair| &pair.key).collect::<Vec<_>>(),
        [&held]
    );
    assert!(!between.took.load(Ordering::SeqCst));
    let other_turn = finished(between.delete_if(&held, stamp.clone())).unwrap();
    assert!(
        other_turn,
        "the key is deleted where its stamp is the one held"
    );
    assert!(
        between.took.load(Ordering::SeqCst),
        "the other took its turn"
    );
    assert_eq!(finished(between.get(&held)).unwrap(), None);
    assert!(!finished(between.delete_if(&held, stamp)).unwrap());
    assert_eq!(between.calls.load(Ordering::SeqCst), 5);
}

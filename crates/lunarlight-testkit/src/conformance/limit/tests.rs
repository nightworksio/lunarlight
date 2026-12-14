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

/// Each flaw fails exactly the cases it is named with, and each for the
/// reason it is named with.
#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    let lost = "the record kept changing: each of 6 tries, made one after the other without waiting, lost to another writer";
    let burst = "a subject s burst goes and the next request is refused";
    let filled = "a bucket fills again by its rate";
    let apart = "each subject and each limit keeps a bucket of its own";
    let chained = "a chain refused by a later limit gives back what it took";
    let swept = "a full bucket is swept away";
    let taken = "a bucket taken from while it is swept keeps its count";
    let raced = "of isolates that ask at once no more go than the burst";
    for (flaw, fails) in [
        (
            Flaw::WritesBlindly,
            &[(
                raced,
                "other than the burst went of the isolates that asked at once",
            )][..],
        ),
        (
            Flaw::NeverMakes,
            &[
                (burst, lost),
                (filled, lost),
                (apart, lost),
                (chained, lost),
                (swept, lost),
                (taken, lost),
                (raced, lost),
            ],
        ),
        (
            Flaw::NeverReplaces,
            &[
                (burst, lost),
                (filled, lost),
                (chained, lost),
                (taken, lost),
                (raced, lost),
            ],
        ),
        (Flaw::NeverDeletes, &[(swept, lost)]),
        (
            Flaw::DeletesBlindly,
            &[(
                taken,
                "a bucket swept as it was taken from lost what was taken",
            )],
        ),
        (
            Flaw::LeavesItEmpty,
            &[(
                swept,
                "what the store holds is not a record of the type asked for: not a bucket as it is kept, an object of its full_at_ms alone",
            )],
        ),
        (
            Flaw::ListsNothing,
            &[(swept, "a full bucket was not swept")],
        ),
    ] {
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

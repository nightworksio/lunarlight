use super::*;
use crate::FakeKv;
use crate::conformance::flawed::{Flaw, Store};
use crate::testing::finished;

#[test]
fn a_lease_over_a_sound_store_passes_again_and_again() {
    let kv = FakeKv::default();
    for _ in 0..2 {
        assert_eq!(finished(lease_conformance().run(&kv)), Ok(()));
    }
    let interleaved = Store::new(None);
    assert_eq!(finished(lease_conformance().run(&interleaved)), Ok(()));
}

/// Each flaw, and the cases it fails, each with why.
const FAILS: &[(Flaw, &[(&str, &str)])] = &[
    (
        Flaw::WritesBlindly,
        &[
            (
                "a holder renews and releases its lease",
                "a lease was renewed as it was before its renewal",
            ),
            (
                "a lease past its time is taken over",
                "the old holder renewed a lease taken over",
            ),
            (
                "of runners that ask at once one holds the lease",
                "other than one of them holds the lease",
            ),
            (
                "of runners that take over at once one holds the lease",
                "other than one of them took over the lease",
            ),
        ],
    ),
    (
        Flaw::NeverMakes,
        &[
            ("one runner holds a lease at a time", NOBODY),
            ("a holder renews and releases its lease", NOBODY),
            ("a lease past its time is taken over", NOBODY),
            (
                "of runners that ask at once one holds the lease",
                "other than one of them holds the lease",
            ),
            (
                "of runners that take over at once one holds the lease",
                NOBODY,
            ),
            ("a lease taken up after it lapsed counts each lapse", NOBODY),
            ("the work whose lease lapsed is found and taken up", NOBODY),
        ],
    ),
    (
        Flaw::NeverReplaces,
        &[
            (
                "a holder renews and releases its lease",
                "its holder did not renew a lease",
            ),
            (
                "a lease past its time is taken over",
                "a lease past its time was not taken over",
            ),
            (
                "of runners that take over at once one holds the lease",
                "other than one of them took over the lease",
            ),
            (
                "a lease taken up after it lapsed counts each lapse",
                "a lease past its time was not taken over",
            ),
            (
                "the work whose lease lapsed is found and taken up",
                "the work whose lease lapsed was not taken up",
            ),
        ],
    ),
    (
        Flaw::NeverDeletes,
        &[
            (
                "a holder renews and releases its lease",
                "its holder did not release a lease",
            ),
            (
                "a lease taken up after it lapsed counts each lapse",
                "its holder did not release a lease",
            ),
        ],
    ),
    (
        Flaw::DeletesBlindly,
        &[(
            "a lease past its time is taken over",
            "the old holder released a lease taken over",
        )],
    ),
    (
        Flaw::LeavesItEmpty,
        &[
            (
                "a holder renews and releases its lease",
                "a released lease was not taken",
            ),
            (
                "a lease taken up after it lapsed counts each lapse",
                "a released lease was not taken",
            ),
        ],
    ),
    (
        Flaw::ListsNothing,
        &[(
            "the work whose lease lapsed is found and taken up",
            "other than the work whose lease lapsed was found",
        )],
    ),
];

/// Each flaw fails exactly the cases it is named with, and each for the
/// reason it is named with.
#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    for &(flaw, fails) in FAILS {
        let failures = finished(lease_conformance().run(&Store::new(Some(flaw)))).unwrap_err();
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

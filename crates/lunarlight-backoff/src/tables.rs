//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the latest instant a
//! breaker holds, the standard trip, and the names of every admission and
//! outcome.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{AdmissionKind, MOST_INSTANT_MS, Outcome, Trip};

#[test]
fn the_tables_are_the_constants() {
    let standard = Trip::STANDARD;
    let outcomes = [
        Outcome::Answered,
        Outcome::Failed(None),
        Outcome::Throttled(None),
        Outcome::Untold,
    ];
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ADMISSION_KINDS": AdmissionKind::ALL.map(AdmissionKind::name),
            "MOST_INSTANT_MS": MOST_INSTANT_MS,
            "OUTCOMES": outcomes.map(Outcome::name),
            "STANDARD_TRIP": {
                "failures": standard.failures,
                "first_ms": u64::try_from(standard.pause.first.as_millis()).unwrap(),
                "longest_ms": u64::try_from(standard.pause.longest.as_millis()).unwrap(),
                "jitter": standard.pause.jitter,
                "trial_ms": u64::try_from(standard.trial.as_millis()).unwrap(),
            },
        }))
        .unwrap();
}

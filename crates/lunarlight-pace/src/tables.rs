//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the standard retry and the
//! one that never sends again, each wait in milliseconds, the most times a
//! request is sent, how many times a change to a breaker is tried, and the
//! units an allowance counts in, each as it is named for one and for many.

use lunarlight_testkit::tables::Tables;
use serde_json::{Value, json};

use crate::breaking::TRIES;
use crate::{MOST_SENDINGS, Retry, Unit};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "MOST_SENDINGS": MOST_SENDINGS,
            "RETRY": {
                "NEVER": settings(&Retry::NEVER),
                "STANDARD": settings(&Retry::STANDARD),
            },
            "TRIES": TRIES,
            "UNITS": {
                "BYTES": names(Unit::BYTES),
                "CHARACTERS": names(Unit::CHARACTERS),
                "REQUESTS": names(Unit::REQUESTS),
                "TOKENS": names(Unit::TOKENS),
            },
        }))
        .unwrap();
}

/// A retry's settings, each wait in milliseconds, the unit every twin
/// counts a wait in.
fn settings(retry: &Retry) -> Value {
    json!({
        "attempts": retry.attempts,
        "longest_ms": u64::try_from(retry.longest.as_millis()).unwrap(),
        "reset": retry.reset,
        "timed_out": retry.timed_out,
        "wait_ms": u64::try_from(retry.wait.as_millis()).unwrap(),
    })
}

/// A unit as it is named for one of it and for many.
fn names(unit: Unit) -> Value {
    json!([unit.one(), unit.many()])
}

//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the standard retry and the
//! one that never sends again, each wait in milliseconds, the most times a
//! request is sent, how many times a change to a breaker is tried, and the
//! units an allowance counts in, each as it is named for one and for many.

use lunarlight_testkit::tables::Tables;
use serde_json::{Value, json};

use crate::breaking::MOST_TRIES;
use crate::{Currency, MOST_SENDINGS, Retry};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "MOST_SENDINGS": MOST_SENDINGS,
            "RETRY": {
                "NEVER": settings(&Retry::NEVER),
                "STANDARD": settings(&Retry::STANDARD),
            },
            "MOST_TRIES": MOST_TRIES,
            "CURRENCIES": {
                "BYTES": names(Currency::BYTES),
                "CHARACTERS": names(Currency::CHARACTERS),
                "REQUESTS": names(Currency::REQUESTS),
                "TOKENS": names(Currency::TOKENS),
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
fn names(unit: Currency) -> Value {
    json!([unit.one(), unit.many()])
}

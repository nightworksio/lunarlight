//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: what a process that ends on
//! a problem exits with, the retry a caller is given where it names none,
//! each wait in milliseconds, the version of the index file, and what an
//! extension member of a problem is held to.

use std::time::Duration;

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::index::VERSION;
use crate::member::{MOST_MEMBER_BYTES, MOST_MEMBER_DEPTH, MOST_MEMBER_NAME, MOST_MEMBERS};
use crate::{FAILURE, Retry};

/// `wait` in milliseconds, the unit every twin counts a wait in.
fn millis(wait: Duration) -> u64 {
    u64::try_from(wait.as_millis()).unwrap()
}

#[test]
fn the_tables_are_the_constants() {
    let retry = Retry::DEFAULT;
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "FAILURE": FAILURE,
            "RETRY": {
                "attempts": retry.attempts,
                "first_ms": millis(retry.backoff.first),
                "jitter": retry.backoff.jitter,
                "longest_ms": millis(retry.backoff.longest),
            },
            "VERSION": VERSION,
            "MOST_MEMBERS": MOST_MEMBERS,
            "MOST_MEMBER_NAME": MOST_MEMBER_NAME,
            "MOST_MEMBER_BYTES": MOST_MEMBER_BYTES,
            "MOST_MEMBER_DEPTH": MOST_MEMBER_DEPTH,
        }))
        .unwrap();
}

//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the limits a stream is read
//! within where its caller sets none, and the longest wait a stream asks
//! for, in milliseconds.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Limits, MOST_RETRY};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "LIMITS": {
                "line": limits.most_line(),
                "event": limits.most_event(),
                "held": limits.most_held(),
            },
            "MOST_RETRY": MOST_RETRY,
        }))
        .unwrap();
}

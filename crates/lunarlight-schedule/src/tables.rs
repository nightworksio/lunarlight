//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the longest text read, the
//! most minutes of an interval, the
//! shortcuts an expression may be, and how many days a stretch of a window
//! is looked for either side of an instant's.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Interval, MOST_BYTES, SHORTCUTS, quiet, weekly};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "MOST_BYTES": MOST_BYTES,
            "MOST_MINUTES": Interval::MOST_MINUTES,
            "SHORTCUTS": SHORTCUTS,
            "QUIET_DAYS_AHEAD": quiet::DAYS_AHEAD,
            "WEEKLY_DAYS_BEFORE": weekly::DAYS_BEFORE,
            "WEEKLY_DAYS_AFTER": weekly::DAYS_AFTER,
        }))
        .unwrap();
}

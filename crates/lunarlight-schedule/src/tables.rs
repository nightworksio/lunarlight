//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the longest text read, the
//! most minutes of an interval, the
//! largest step of each field, the shortcuts an expression may be, and how many days a stretch of a window
//! is looked for either side of an instant's.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Field, Interval, MOST_BYTES, SHORTCUTS, quiet, weekly};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "MOST_BYTES": MOST_BYTES,
            "MOST_MINUTES": Interval::MOST_MINUTES,
            "MOST_STEPS": Field::ALL.map(|field| (field.name(), field.most_step())),
            "SHORTCUTS": SHORTCUTS,
            "QUIET_DAYS_AHEAD": quiet::DAYS_AHEAD,
            "WEEKLY_DAYS_BEFORE": weekly::DAYS_BEFORE,
            "WEEKLY_DAYS_AFTER": weekly::DAYS_AFTER,
        }))
        .unwrap();
}

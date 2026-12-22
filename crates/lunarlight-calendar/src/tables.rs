//! The constant the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the days of the 400 years
//! the calendar repeats after.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::ERA;

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({ "ERA": ERA }))
        .unwrap();
}

//! The bound the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::MOST_TITLE_BYTES;

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({ "MOST_TITLE_BYTES": MOST_TITLE_BYTES }))
        .unwrap();
}

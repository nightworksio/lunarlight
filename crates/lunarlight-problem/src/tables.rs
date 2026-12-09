//! The constant the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the version of the index
//! file.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::index::VERSION;

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({ "VERSION": VERSION }))
        .unwrap();
}

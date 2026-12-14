//! The names the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read, in the order the variants are
//! declared.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::Forge;

#[test]
fn the_tables_are_the_constants() {
    let forges: Vec<&str> = Forge::ALL.iter().map(|forge| forge.name()).collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({ "FORGES": forges }))
        .unwrap();
}

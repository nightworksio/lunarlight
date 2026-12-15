//! The names the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read: each place a policy may let a
//! connection lead, so a policy is written the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::Outward;

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "OUTWARD": Outward::ALL.map(Outward::name),
        }))
        .unwrap();
}

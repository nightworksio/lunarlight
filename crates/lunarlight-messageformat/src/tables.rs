//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the kinds of error an
//! application's function answers with.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::FunctionErrorKind;

#[test]
fn the_tables_are_the_constants() {
    let kinds: Vec<&str> = FunctionErrorKind::ALL
        .iter()
        .map(|kind| kind.name())
        .collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({ "FUNCTION_ERROR_KINDS": kinds }))
        .unwrap();
}

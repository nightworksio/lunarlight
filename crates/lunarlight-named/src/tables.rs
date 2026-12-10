//! The budget the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::Budget;

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "STANDARD_BUDGET": {
                "fewest": Budget::STANDARD.fewest(),
                "letters_per_edit": Budget::STANDARD.letters_per_edit(),
            },
        }))
        .unwrap();
}

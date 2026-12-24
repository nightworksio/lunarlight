//! The budget and the casings the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: the casings by
//! their names, in the order of those names.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Budget, Casing};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "CASINGS": Casing::ALL.map(Casing::name),
            "STANDARD_BUDGET": {
                "fewest": Budget::STANDARD.fewest(),
                "letters_per_edit": Budget::STANDARD.letters_per_edit(),
            },
        }))
        .unwrap();
}

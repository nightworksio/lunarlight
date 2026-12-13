//! The bound the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{
    MOST_FIELD_BYTES, MOST_MESSAGE_BYTES, MOST_PATTERN_BYTES, MOST_TITLE_BYTES, MOST_UPDATES,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "MOST_FIELD_BYTES": MOST_FIELD_BYTES,
            "MOST_MESSAGE_BYTES": MOST_MESSAGE_BYTES,
            "MOST_PATTERN_BYTES": MOST_PATTERN_BYTES,
            "MOST_TITLE_BYTES": MOST_TITLE_BYTES,
            "MOST_UPDATES": MOST_UPDATES,
        }))
        .unwrap();
}

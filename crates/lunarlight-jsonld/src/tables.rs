//! The bounds and the kinds the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: each kind with
//! what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{DEPTH, DurationError, HTML_DEPTH, PAGE_BYTES, TYPE, VOCABULARIES};

#[test]
fn the_tables_are_the_constants() {
    let kinds = DurationError::ALL.map(|error| json!([error.kind(), error.to_string()]));
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "DEPTH": DEPTH,
            "DURATION_KINDS": kinds,
            "HTML_DEPTH": HTML_DEPTH,
            "PAGE_BYTES": PAGE_BYTES,
            "TYPE": TYPE,
            "VOCABULARIES": VOCABULARIES,
        }))
        .unwrap();
}

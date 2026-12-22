//! The bounds the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the longest tag that is
//! read, and how many entries of an `Accept-Language` header are.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{AcceptLanguage, Tag};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "MOST_BYTES": Tag::MOST_BYTES,
            "MOST_ENTRIES": AcceptLanguage::MOST_ENTRIES,
        }))
        .unwrap();
}

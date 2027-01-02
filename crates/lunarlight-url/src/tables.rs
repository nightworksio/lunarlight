//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the special schemes with
//! their default ports, and the most bytes of a text read as a URL.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{MOST_URL_BYTES, SPECIAL_SCHEMES};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "MOST_URL_BYTES": MOST_URL_BYTES,
            "SPECIAL_SCHEMES": SPECIAL_SCHEMES,
        }))
        .unwrap();
}

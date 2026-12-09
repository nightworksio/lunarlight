//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds of the coding of
//! a push message, so that no implementation writes past what another
//! reads.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{AUTH_LENGTH, FEWEST_RECORD_BYTES, MOST_PUSH_BYTES, PUSH_RECORD_SIZE, SALT_LENGTH};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "AUTH_LENGTH": AUTH_LENGTH,
            "FEWEST_RECORD_BYTES": FEWEST_RECORD_BYTES,
            "MOST_PUSH_BYTES": MOST_PUSH_BYTES,
            "PUSH_RECORD_SIZE": PUSH_RECORD_SIZE,
            "SALT_LENGTH": SALT_LENGTH,
        }))
        .unwrap();
}

//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: every bound and every kind
//! of error with what it says and whether it refuses a request.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{ABSOLUTE, ID_BYTES, IDLE, KEY_PREFIX, KINDS, SAFE_METHODS, TOUCH};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "KINDS": KINDS
                .iter()
                .map(|kind| json!([kind.name(), kind.to_string(), kind.refused()]))
                .collect::<Vec<_>>(),
            "ABSOLUTE": ABSOLUTE.as_secs(),
            "ID_BYTES": ID_BYTES,
            "IDLE": IDLE.as_secs(),
            "KEY_PREFIX": KEY_PREFIX,
            "SAFE_METHODS": SAFE_METHODS,
            "TOUCH": TOUCH.as_secs(),
        }))
        .unwrap();
}

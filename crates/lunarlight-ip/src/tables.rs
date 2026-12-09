//! The bounds and the kinds the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: each kind with
//! what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Error, KEY_PREFIX_V6, MOST_ADDRESS_BYTES, MOST_RANGE_BYTES};

#[test]
fn the_tables_are_the_constants() {
    let kinds = [
        Error::Empty,
        Error::TooLong,
        Error::Zone,
        Error::Address,
        Error::Prefix,
        Error::HostBits,
    ]
    .map(|kind| json!([kind.kind(), kind.to_string()]));
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "KEY_PREFIX_V6": KEY_PREFIX_V6,
            "KINDS": kinds,
            "MOST_ADDRESS_BYTES": MOST_ADDRESS_BYTES,
            "MOST_RANGE_BYTES": MOST_RANGE_BYTES,
        }))
        .unwrap();
}

//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: every bound of the form, so
//! that no implementation writes a token another refuses, and every kind
//! of error with what it says and whether it refuses a presented token.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::testing::KINDS;
use crate::{
    ED25519_BYTES, FEWEST_KEY_BYTES, HASH_PREFIX, HMAC_BYTES, LABEL, LEEWAY, MOST_LIFE,
    MOST_NAME_BYTES, MOST_SECOND, MOST_SUBJECT_BYTES, MOST_TOKEN_BYTES, NONCE_BYTES, RANDOM_BYTES,
    VERSION, VERSION_PREFIX,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "KINDS": KINDS
                .iter()
                .map(|kind| json!([kind.name(), kind.to_string(), kind.refused()]))
                .collect::<Vec<_>>(),
            "ED25519_BYTES": ED25519_BYTES,
            "FEWEST_KEY_BYTES": FEWEST_KEY_BYTES,
            "HASH_PREFIX": HASH_PREFIX,
            "HMAC_BYTES": HMAC_BYTES,
            "LABEL": String::from_utf8_lossy(LABEL),
            "LEEWAY": LEEWAY.as_secs(),
            "MOST_LIFE": MOST_LIFE.as_secs(),
            "MOST_NAME_BYTES": MOST_NAME_BYTES,
            "MOST_SECOND": MOST_SECOND,
            "MOST_SUBJECT_BYTES": MOST_SUBJECT_BYTES,
            "MOST_TOKEN_BYTES": MOST_TOKEN_BYTES,
            "NONCE_BYTES": NONCE_BYTES,
            "RANDOM_BYTES": RANDOM_BYTES,
            "VERSION": VERSION,
            "VERSION_PREFIX": VERSION_PREFIX,
        }))
        .unwrap();
}

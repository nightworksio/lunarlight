//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds of what is read
//! from a browser and of what a relying party is configured with, so that
//! no implementation takes what another refuses.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{
    ALGORITHMS, CHALLENGE_LENGTH, FEWEST_CHALLENGE_BYTES, FEWEST_LIFETIME, LIFETIME,
    MOST_APP_ID_BYTES, MOST_CEREMONY_BYTES, MOST_CHALLENGE_BYTES, MOST_CLIENT_DATA_BYTES,
    MOST_CONFIGURATION_BYTES, MOST_EXTENSION_BYTES, MOST_ID_BYTES, MOST_LIFETIME, MOST_LISTED,
    MOST_METADATA_BYTES, MOST_MODEL_KEYS, MOST_MODEL_ROOTS, MOST_MODELS, MOST_NAME_BYTES,
    MOST_RECORD_BYTES, MOST_RESPONSE_BYTES, MOST_SKEW, MOST_STATEMENTS, MOST_TRANSPORT_CHARS,
    MOST_TRANSPORTS, MOST_USER_BYTES,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ALGORITHMS": ALGORITHMS,
            "CHALLENGE_LENGTH": CHALLENGE_LENGTH,
            "FEWEST_CHALLENGE_BYTES": FEWEST_CHALLENGE_BYTES,
            "FEWEST_LIFETIME": FEWEST_LIFETIME,
            "LIFETIME": LIFETIME,
            "MOST_APP_ID_BYTES": MOST_APP_ID_BYTES,
            "MOST_CEREMONY_BYTES": MOST_CEREMONY_BYTES,
            "MOST_CHALLENGE_BYTES": MOST_CHALLENGE_BYTES,
            "MOST_CLIENT_DATA_BYTES": MOST_CLIENT_DATA_BYTES,
            "MOST_CONFIGURATION_BYTES": MOST_CONFIGURATION_BYTES,
            "MOST_EXTENSION_BYTES": MOST_EXTENSION_BYTES,
            "MOST_ID_BYTES": MOST_ID_BYTES,
            "MOST_LIFETIME": MOST_LIFETIME,
            "MOST_LISTED": MOST_LISTED,
            "MOST_METADATA_BYTES": MOST_METADATA_BYTES,
            "MOST_MODEL_KEYS": MOST_MODEL_KEYS,
            "MOST_MODEL_ROOTS": MOST_MODEL_ROOTS,
            "MOST_MODELS": MOST_MODELS,
            "MOST_NAME_BYTES": MOST_NAME_BYTES,
            "MOST_RECORD_BYTES": MOST_RECORD_BYTES,
            "MOST_RESPONSE_BYTES": MOST_RESPONSE_BYTES,
            "MOST_SKEW": MOST_SKEW,
            "MOST_STATEMENTS": MOST_STATEMENTS,
            "MOST_TRANSPORT_CHARS": MOST_TRANSPORT_CHARS,
            "MOST_TRANSPORTS": MOST_TRANSPORTS,
            "MOST_USER_BYTES": MOST_USER_BYTES,
        }))
        .unwrap();
}

//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds of the coding of
//! a push message, so that no implementation writes past what another
//! reads, and those of a VAPID token, so that none signs one another
//! refuses.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::vapid::{LIFETIME, MOST_AUDIENCE_BYTES, MOST_LIFETIME, MOST_SUBJECT_BYTES};
use crate::{
    AUTH_LENGTH, FEWEST_RECORD_BYTES, Limits, MOST_PUSH_BYTES, PUSH_RECORD_SIZE, SALT_LENGTH,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "AUTH_LENGTH": AUTH_LENGTH,
            "FEWEST_RECORD_BYTES": FEWEST_RECORD_BYTES,
            "JWK_LIMITS": { "bytes": Limits::new().most_bytes(), "keys": Limits::new().most_keys() },
            "MOST_PUSH_BYTES": MOST_PUSH_BYTES,
            "PUSH_RECORD_SIZE": PUSH_RECORD_SIZE,
            "SALT_LENGTH": SALT_LENGTH,
            "VAPID_LIFETIME_SECONDS": LIFETIME.as_secs(),
            "VAPID_MOST_AUDIENCE_BYTES": MOST_AUDIENCE_BYTES,
            "VAPID_MOST_LIFETIME_SECONDS": MOST_LIFETIME.as_secs(),
            "VAPID_MOST_SUBJECT_BYTES": MOST_SUBJECT_BYTES,
        }))
        .unwrap();
}

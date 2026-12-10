//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds of the coding of
//! a push message, so that no implementation writes past what another
//! reads, and those of a VAPID token, so that none signs one another
//! refuses; the length of an ML-DSA key of each parameter set, and the
//! largest DER tag number read, so that every reader takes the same keys
//! and the same tags.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::der::MOST_TAG_NUMBER;
use crate::vapid::{LIFETIME, MOST_AUDIENCE_BYTES, MOST_LIFETIME, MOST_SUBJECT_BYTES};
use crate::{
    AUTH_LENGTH, FEWEST_RECORD_BYTES, Limits, ML_DSA_44_LENGTH, ML_DSA_65_LENGTH, ML_DSA_87_LENGTH,
    MOST_PUSH_BYTES, PUSH_RECORD_SIZE, SALT_LENGTH,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "AUTH_LENGTH": AUTH_LENGTH,
            "FEWEST_RECORD_BYTES": FEWEST_RECORD_BYTES,
            "JWK_LIMITS": { "bytes": Limits::new().most_bytes(), "keys": Limits::new().most_keys() },
            "ML_DSA_LENGTHS": {
                "ml_dsa_44": ML_DSA_44_LENGTH,
                "ml_dsa_65": ML_DSA_65_LENGTH,
                "ml_dsa_87": ML_DSA_87_LENGTH,
            },
            "MOST_PUSH_BYTES": MOST_PUSH_BYTES,
            "MOST_TAG_NUMBER": MOST_TAG_NUMBER,
            "PUSH_RECORD_SIZE": PUSH_RECORD_SIZE,
            "SALT_LENGTH": SALT_LENGTH,
            "VAPID_LIFETIME_SECONDS": LIFETIME.as_secs(),
            "VAPID_MOST_AUDIENCE_BYTES": MOST_AUDIENCE_BYTES,
            "VAPID_MOST_LIFETIME_SECONDS": MOST_LIFETIME.as_secs(),
            "VAPID_MOST_SUBJECT_BYTES": MOST_SUBJECT_BYTES,
        }))
        .unwrap();
}

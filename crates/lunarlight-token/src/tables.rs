//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: every bound of the form, so
//! that no implementation writes a token another refuses, and every kind
//! of error with what it says and whether it refuses a presented token.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::testing::KINDS;
use crate::{
    CODE_LABEL, DIGITS, DRAWN_BYTES, ED25519_BYTES, FEWEST_DIGITS, FEWEST_KEY_BYTES, HASH_PREFIX,
    HMAC_BYTES, KEPT_PREFIX, LABEL, LEEWAY, MOST_DIGITS, MOST_DRAWS, MOST_LIFE, MOST_NAME_BYTES,
    MOST_SECOND, MOST_SUBJECT_BYTES, MOST_TOKEN_BYTES, NONCE_BYTES, RANDOM_BYTES, TOTP_DIGITS,
    TOTP_FEWEST_SECRET_BYTES, TOTP_MOST_DIGITS, TOTP_MOST_SECRET_BYTES, TOTP_MOST_STEP,
    TOTP_SECRET_BYTES, TOTP_STEP, TOTP_WINDOW, VERSION, VERSION_PREFIX,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "KINDS": KINDS
                .iter()
                .map(|kind| json!([kind.name(), kind.to_string(), kind.refused()]))
                .collect::<Vec<_>>(),
            "CODE_LABEL": String::from_utf8_lossy(CODE_LABEL),
            "DIGITS": DIGITS,
            "DRAWN_BYTES": DRAWN_BYTES,
            "ED25519_BYTES": ED25519_BYTES,
            "FEWEST_DIGITS": FEWEST_DIGITS,
            "KEPT_PREFIX": KEPT_PREFIX,
            "MOST_DIGITS": MOST_DIGITS,
            "MOST_DRAWS": MOST_DRAWS,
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
            "TOTP_DIGITS": TOTP_DIGITS,
            "TOTP_FEWEST_SECRET_BYTES": TOTP_FEWEST_SECRET_BYTES,
            "TOTP_MOST_DIGITS": TOTP_MOST_DIGITS,
            "TOTP_MOST_SECRET_BYTES": TOTP_MOST_SECRET_BYTES,
            "TOTP_MOST_STEP": TOTP_MOST_STEP,
            "TOTP_SECRET_BYTES": TOTP_SECRET_BYTES,
            "TOTP_STEP": TOTP_STEP,
            "TOTP_WINDOW": TOTP_WINDOW,
            "VERSION": VERSION,
            "VERSION_PREFIX": VERSION_PREFIX,
        }))
        .unwrap();
}

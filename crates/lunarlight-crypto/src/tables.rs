//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds of the coding of
//! a push message, so that no implementation writes past what another
//! reads, and those of a VAPID token, so that none signs one another
//! refuses; the length of an ML-DSA key of each parameter set, and the
//! largest DER tag number read, so that every reader takes the same keys
//! and the same tags; and the lengths, the defaults and the bounds of a
//! password's hash and the floor of cost one is made at, so that every
//! implementation makes and reads the same hashes; the dates and the
//! common name a certificate is made with, so
//! that every implementation makes the same certificates, and the most
//! names one is read with; the most bytes of a revocation list, so that no
//! implementation reads one another refuses; and the PKCS#8 a
//! key's seed or scalar is written into for a host to import, in hex, so
//! that every implementation hands a host the same bytes; and the lengths
//! of a sealed value's salt, nonce and tag, so that every implementation
//! lays one out alike.

use lunarlight_encoding::encode_hex;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::der::MOST_TAG_NUMBER;
use crate::password::{
    FEWEST_HASH_BYTES, FEWEST_PASSWORD_CHARS, FEWEST_SALT_BYTES, FLOOR_ARGON2_WORK,
    FLOOR_BCRYPT_COST, FLOOR_QT_ITERATIONS, Hashing, MOST_BCRYPT_BYTES, MOST_HASH_BYTES,
    MOST_PASSWORD_BYTES, MOST_SALT_BYTES, MOST_WRITTEN_BYTES,
};
use crate::vapid::{LIFETIME, MOST_AUDIENCE_BYTES, MOST_LIFETIME, MOST_SUBJECT_BYTES};
use crate::x509::{FIRST_SECOND, LAST_SECOND, MOST_COMMON_NAME, MOST_LIST_BYTES, MOST_NAMES};
use crate::{
    AUTH_LENGTH, ED25519_PKCS8_PREFIX, FEWEST_RECORD_BYTES, Limits, ML_DSA_44_LENGTH,
    ML_DSA_65_LENGTH, ML_DSA_87_LENGTH, MOST_PUSH_BYTES, NONCE_LENGTH, P256_UNPAIRED_PKCS8_PREFIX,
    PUSH_RECORD_SIZE, SALT_LENGTH, SEALED_SALT_LENGTH, SEALING_KEY_LENGTH, SEALING_KEY_PURPOSE,
    SEALING_KEY_VERSION, TAG_LENGTH,
};

/// What a way of hashing is made of: Argon2id's memory, passes and lanes,
/// bcrypt's cost and Qt's iterations.
fn parameters(hashing: Hashing) -> serde_json::Value {
    match hashing {
        Hashing::Argon2id {
            memory,
            passes,
            lanes,
        } => json!({ "lanes": lanes, "memory": memory, "passes": passes }),
        Hashing::Bcrypt { cost } => json!(cost),
        Hashing::QtPbkdf2Sha512 { iterations } => json!(iterations),
    }
}

/// The defaults and the bounds of a password's hash.
fn password() -> serde_json::Value {
    let limits = crate::password::Limits::new();
    json!({
        "argon2id": parameters(Hashing::ARGON2ID),
        "bcrypt_cost": parameters(Hashing::BCRYPT),
        "fewest_hash_bytes": FEWEST_HASH_BYTES,
        "fewest_password_chars": FEWEST_PASSWORD_CHARS,
        "fewest_salt_bytes": FEWEST_SALT_BYTES,
        "floor": {
            "argon2id_work": FLOOR_ARGON2_WORK,
            "bcrypt_cost": FLOOR_BCRYPT_COST,
            "qt_iterations": FLOOR_QT_ITERATIONS,
        },
        "limits": {
            "cost": limits.most_cost(),
            "lanes": limits.most_lanes(),
            "memory": limits.most_memory(),
            "passes": limits.most_passes(),
        },
        "most_bcrypt_bytes": MOST_BCRYPT_BYTES,
        "most_hash_bytes": MOST_HASH_BYTES,
        "most_password_bytes": MOST_PASSWORD_BYTES,
        "most_salt_bytes": MOST_SALT_BYTES,
        "most_written_bytes": MOST_WRITTEN_BYTES,
        "qt_iterations": parameters(Hashing::QT_PBKDF2_SHA512),
        "salt_length": crate::password::SALT_LENGTH,
    })
}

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
            "PASSWORD": password(),
            "PKCS8_PREFIXES": {
                "ed25519": encode_hex(&ED25519_PKCS8_PREFIX),
                "p256_unpaired": encode_hex(&P256_UNPAIRED_PKCS8_PREFIX),
            },
            "PUSH_RECORD_SIZE": PUSH_RECORD_SIZE,
            "SALT_LENGTH": SALT_LENGTH,
            "SEALED": {
                "nonce_length": NONCE_LENGTH,
                "salt_length": SEALED_SALT_LENGTH,
                "tag_length": TAG_LENGTH,
            },
            "SEALING_KEY": {
                "length": SEALING_KEY_LENGTH,
                "purpose": SEALING_KEY_PURPOSE,
                "version": SEALING_KEY_VERSION,
            },
            "VAPID_LIFETIME_SECONDS": LIFETIME.as_secs(),
            "VAPID_MOST_AUDIENCE_BYTES": MOST_AUDIENCE_BYTES,
            "VAPID_MOST_LIFETIME_SECONDS": MOST_LIFETIME.as_secs(),
            "VAPID_MOST_SUBJECT_BYTES": MOST_SUBJECT_BYTES,
            "X509_MADE": {
                "first_second": FIRST_SECOND,
                "last_second": LAST_SECOND,
                "most_common_name": MOST_COMMON_NAME,
            },
            "X509_MOST_LIST_BYTES": MOST_LIST_BYTES,
            "X509_MOST_NAMES": MOST_NAMES,
        }))
        .unwrap();
}

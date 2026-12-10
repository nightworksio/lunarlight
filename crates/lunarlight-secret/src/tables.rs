//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the marker, the words a
//! setting's name is withheld by, the headers whose value is a credential,
//! the shortest key a path carries, and the one rule a JWT is told by, with
//! the pieces its near misses are made of.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::secret::{NAMED, REDACTED};
use crate::testing::JWT_PIECES;
use crate::withheld::address::KEY_LENGTH;
use crate::withheld::names::SECRET_HEADERS;
use crate::withheld::{ACCOUNT_WORDS, CREDENTIAL_WORDS, JWT, WHOLE_WORDS};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ACCOUNT_WORDS": ACCOUNT_WORDS,
            "CREDENTIAL_WORDS": CREDENTIAL_WORDS,
            "JWT": JWT,
            "JWT_PIECES": JWT_PIECES,
            "KEY_LENGTH": KEY_LENGTH,
            "NAMED": NAMED,
            "REDACTED": REDACTED,
            "SECRET_HEADERS": SECRET_HEADERS,
            "WHOLE_WORDS": WHOLE_WORDS,
        }))
        .unwrap();
}

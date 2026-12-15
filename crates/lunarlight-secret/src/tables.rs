//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the marker and what every
//! redaction opens with, the value a stand-in holds, the words a setting's name is withheld by, the
//! headers whose value is a credential, the shortest key a path carries,
//! and the one rule a JWT is told by, with the pieces its near misses are
//! made of. With them go the classes of
//! characters a word is read by, as the pinned Rust's Unicode has them: the
//! twins hold tables of their own, and their tests hold every code point of
//! those tables to these, so a Unicode the toolchain moves to fails there
//! rather than answering otherwise.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::secret::{NAMED, REDACTED, REDACTED_PREFIX, STAND_IN};
use crate::testing::JWT_PIECES;
use crate::withheld::address::KEY_LENGTH;
use crate::withheld::names::SECRET_HEADERS;
use crate::withheld::{ACCOUNT_WORDS, CREDENTIAL_WORDS, JWT, WHOLE_WORDS};

/// The ranges of the characters `holds` takes, each written `FIRST..LAST`
/// in hexadecimal, as Unicode's own files write a range.
fn ranges(holds: fn(char) -> bool) -> Vec<String> {
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for character in (char::MIN..=char::MAX).filter(|&character| holds(character)) {
        let point = u32::from(character);
        match ranges.last_mut() {
            Some((_, last)) if last.checked_add(1) == Some(point) => *last = point,
            _ => ranges.push((point, point)),
        }
    }
    ranges
        .into_iter()
        .map(|(first, last)| format!("{first:04X}..{last:04X}"))
        .collect()
}

#[test]
fn the_tables_are_the_constants() {
    let (major, minor, update) = char::UNICODE_VERSION;
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ACCOUNT_WORDS": ACCOUNT_WORDS,
            "ALPHABETIC": ranges(char::is_alphabetic),
            "CREDENTIAL_WORDS": CREDENTIAL_WORDS,
            "JWT": JWT,
            "JWT_PIECES": JWT_PIECES,
            "KEY_LENGTH": KEY_LENGTH,
            "LOWERCASE": ranges(char::is_lowercase),
            "NAMED": NAMED,
            "NUMERIC": ranges(char::is_numeric),
            "REDACTED": REDACTED,
            "REDACTED_PREFIX": REDACTED_PREFIX,
            "SECRET_HEADERS": SECRET_HEADERS,
            "STAND_IN": STAND_IN,
            "UNICODE_VERSION": format!("{major}.{minor}.{update}"),
            "WHITE_SPACE": ranges(char::is_whitespace),
            "WHOLE_WORDS": WHOLE_WORDS,
        }))
        .unwrap();
}

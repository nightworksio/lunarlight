//! The constants the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read.
//!
//! They are the marker and what every redaction opens with, the value a
//! stand-in holds, the words a setting's name is withheld by, the headers whose
//! value is a credential, the shortest key a path carries, the prefixes of
//! vendors' keys and the pattern each vendor's keys are written in, and the one
//! rule a JWT is told by, with the pieces its near misses are made of.
//!
//! With them go the classes of characters a word is read by, as
//! `lunarlight-unicode`'s tables have them at its one version: each twin reads
//! a copy of those tables, and its tests hold every code point of the copy to
//! these.

use std::collections::BTreeMap;

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::secret::{NAMED, REDACTED, REDACTED_PREFIX, STAND_IN};
use crate::testing::JWT_PIECES;
use lunarlight_withheld::tables::{
    COMMIT, COMMIT_WORDS, JOINTS, KEY_LENGTH, KEY_NAMES, MOST_NUMBER, MOST_SHORT_CHARS,
    SECRET_HEADERS, SEGMENT_WORDS,
};
use lunarlight_withheld::{
    ACCOUNT_WORDS, CREDENTIAL_WORDS, JWT, KEY_KINDED, KEY_PREFIXES, WHOLE_WORDS, key_pattern,
};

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
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ACCOUNT_WORDS": ACCOUNT_WORDS,
            "ALPHABETIC": ranges(lunarlight_unicode::is_alphabetic),
            "COMMIT_WORDS": COMMIT_WORDS,
            "CREDENTIAL_WORDS": CREDENTIAL_WORDS,
            "JWT": JWT,
            "JWT_PIECES": JWT_PIECES,
            "KEY_LENGTH": KEY_LENGTH,
            "KEY_NAMES": KEY_NAMES,
            "KEY_PIECES": {
                "COMMIT": COMMIT,
                "JOINTS": String::from_iter(JOINTS),
                "MOST_NUMBER": MOST_NUMBER,
                "SHORT": MOST_SHORT_CHARS,
            },
            "KEY_KINDED": KEY_KINDED,
            "KEY_PATTERNS": KEY_PREFIXES
                .iter()
                .map(|key| (key.vendor, key_pattern(key.vendor)))
                .collect::<BTreeMap<_, _>>(),
            "KEY_PREFIXES": KEY_PREFIXES
                .iter()
                .map(|key| (key.prefix, json!({ "joints": key.joints, "least": key.least })))
                .collect::<BTreeMap<_, _>>(),
            "LOWERCASE": ranges(lunarlight_unicode::is_lowercase),
            "NAMED": NAMED,
            "NUMERIC": ranges(lunarlight_unicode::is_numeric),
            "REDACTED": REDACTED,
            "REDACTED_PREFIX": REDACTED_PREFIX,
            "SECRET_HEADERS": SECRET_HEADERS,
            "SEGMENT_WORDS": SEGMENT_WORDS,
            "STAND_IN": STAND_IN,
            "UNICODE_VERSION": lunarlight_unicode::UNICODE,
            "WHITE_SPACE": ranges(lunarlight_unicode::is_white_space),
            "WHOLE_WORDS": WHOLE_WORDS,
        }))
        .unwrap();
}

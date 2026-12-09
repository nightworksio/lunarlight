//! The lists of characters the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: each range as
//! the code points of its first and its last character.

use std::ops::RangeInclusive;

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{FORMAT, LINE_SEPARATORS};

/// `range` as the code points of its ends.
fn ends(range: &RangeInclusive<char>) -> [u32; 2] {
    [u32::from(*range.start()), u32::from(*range.end())]
}

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "FORMAT": FORMAT.iter().map(ends).collect::<Vec<_>>(),
            "LINE_SEPARATORS": ends(&LINE_SEPARATORS),
        }))
        .unwrap();
}

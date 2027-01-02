//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the limits and the count of
//! values a reader is given where its caller sets none, the most
//! characters a key added is written in, and the names of
//! the ways a plain `<<` key is read and of the readers a text is quoted
//! for, the default first.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Limits, MergeKeys, Options, Quoting};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "LIMITS": { "bytes": limits.most_bytes(), "depth": limits.most_depth() },
            "VALUES": Options::VALUES,
            "MOST_KEY_CHARS": crate::edit::MOST_KEY_CHARS,
            "MERGE_KEYS": MergeKeys::ALL.map(MergeKeys::name),
            "QUOTING": Quoting::ALL.map(Quoting::name),
        }))
        .unwrap();
}

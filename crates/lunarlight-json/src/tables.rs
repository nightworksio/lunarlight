//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the limits a reader is given
//! where its caller sets none, the most spaces an indent is, and how much
//! more than its text a session holds before it compacts.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{COMPACTS_PAST, Limits, MOST_INDENT};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "LIMITS": {
                "bytes": limits.most_bytes(),
                "depth": limits.most_depth(),
            },
            "MOST_INDENT": MOST_INDENT,
            "COMPACTS_PAST": COMPACTS_PAST,
        }))
        .unwrap();
}

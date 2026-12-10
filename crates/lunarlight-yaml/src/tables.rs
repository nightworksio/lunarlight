//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the limits and the count of
//! values a reader is given where its caller sets none.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Limits, Options};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "LIMITS": { "bytes": limits.most_bytes(), "depth": limits.most_depth() },
            "VALUES": Options::VALUES,
        }))
        .unwrap();
}

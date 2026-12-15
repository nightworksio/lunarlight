//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the limits a schema is read
//! and a value checked within where the caller sets none, the dialect, the
//! keywords taken in the order they are applied, the formats asserted, and
//! each kind of error with what it says.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{DIALECT, FORMATS, KEYWORDS, Kind, Limits};

#[test]
fn the_tables_are_the_constants() {
    let kinds = Kind::ALL.map(|kind| json!([kind.name(), kind.to_string()]));
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "DIALECT": DIALECT,
            "FORMATS": FORMATS.as_slice(),
            "KEYWORDS": KEYWORDS.as_slice(),
            "KINDS": kinds,
            "LIMITS": {
                "bytes": limits.most_bytes(),
                "depth": limits.most_depth(),
                "documents": limits.most_documents(),
                "most_depth": Limits::MOST_DEPTH,
                "nesting": limits.most_nesting(),
                "pattern": limits.most_pattern(),
                "schemas": limits.most_schemas(),
                "work": limits.most_work(),
            },
        }))
        .unwrap();
}

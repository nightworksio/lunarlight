//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the limits a schema is read
//! and a value checked within where the caller sets none, the dialect, the
//! keywords taken in the order they are applied, the formats asserted, the
//! name of each kind of error of this crate's own, and of each limit a
//! bound names.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Bound, DIALECT, FORMATS, KEYWORDS, Kind, Limits};

#[test]
fn the_tables_are_the_constants() {
    // A text that is not JSON is named as the JSON reader names it.
    let kinds = [
        Kind::Untaken,
        Kind::Dialect,
        Kind::Invalid,
        Kind::Pattern,
        Kind::Remote,
        Kind::Unresolved,
        Kind::Duplicate,
        Kind::Cycle,
        Kind::TooLarge {
            what: Bound::Bytes,
            limit: 0,
        },
        Kind::TooDeep {
            what: Bound::Depth,
            limit: 0,
        },
        Kind::TooMuch { limit: 0 },
        Kind::Unmodelled,
    ]
    .map(Kind::name);
    let bounds = Bound::ALL.map(Bound::name);
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "BOUNDS": bounds,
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

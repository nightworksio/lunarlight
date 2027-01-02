//! The limits and the names a reader in another language holds itself to,
//! written into `tables.json` for its tests to read, the names in the
//! order the variants are declared.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::header::BLOCK;
use crate::{EntryKind, Limits};

#[test]
fn the_tables_are_the_constants() {
    let kinds: Vec<&str> = EntryKind::ALL.iter().map(|kind| kind.name()).collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "BLOCK": BLOCK,
            "KINDS": kinds,
            // In the order of their names, which is the order they are
            // written in however the JSON is built.
            "LIMITS": {
                "depth": Limits::DEPTH,
                "entries": Limits::ENTRIES,
                "entry_bytes": Limits::ENTRY_BYTES,
                "header_bytes": Limits::HEADER_BYTES,
                "path_bytes": Limits::PATH_BYTES,
                "total_bytes": Limits::TOTAL_BYTES,
            },
        }))
        .unwrap();
}

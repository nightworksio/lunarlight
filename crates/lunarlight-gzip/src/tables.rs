//! The limits a reader in another language holds itself to, written into
//! `tables.json` for its tests to read.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::Limits;

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            // In the order of their names, which is the order they are
            // written in however the JSON is built.
            "LIMITS": {
                "comment_bytes": Limits::COMMENT_BYTES,
                "empty_blocks": Limits::EMPTY_BLOCKS,
                "extra_bytes": Limits::EXTRA_BYTES,
                "members": Limits::MEMBERS,
                "name_bytes": Limits::NAME_BYTES,
                "output_bytes": Limits::OUTPUT_BYTES,
                "ratio": Limits::RATIO,
            },
        }))
        .unwrap();
}

//! The constant the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the version of the index
//! file, and what an extension member of a problem is held to.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::index::VERSION;
use crate::member::{MOST_MEMBER_BYTES, MOST_MEMBER_DEPTH, MOST_MEMBER_NAME, MOST_MEMBERS};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "VERSION": VERSION,
            "MOST_MEMBERS": MOST_MEMBERS,
            "MOST_MEMBER_NAME": MOST_MEMBER_NAME,
            "MOST_MEMBER_BYTES": MOST_MEMBER_BYTES,
            "MOST_MEMBER_DEPTH": MOST_MEMBER_DEPTH,
        }))
        .unwrap();
}

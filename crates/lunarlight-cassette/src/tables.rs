//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the version of the format,
//! the headers a recording keeps and those that carry a credential, the
//! members of a JSON body that name a value, and the bounds of a scrub.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::VERSION;
use crate::credentials::{HEADERS, TELLING};
use crate::json::{NAMED, NAMING};
use crate::marker::LONGEST;
use crate::scrub::{KEPT, LONGEST_BODY};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "HEADERS": HEADERS,
            "KEPT": KEPT,
            "LONGEST": LONGEST,
            "LONGEST_BODY": LONGEST_BODY,
            "NAMED": NAMED,
            "NAMING": NAMING,
            "TELLING": TELLING,
            "VERSION": VERSION,
        }))
        .unwrap();
}

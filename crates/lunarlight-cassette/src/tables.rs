//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the version of the format,
//! the ways to go unanswered it names, the headers a recording keeps and
//! those that carry a credential, what tells a compressed body, the members
//! of a JSON body that name a value, the bounds of a scrub, and what each
//! part of a file has to be.

use lunarlight_http::UnansweredKind;
use lunarlight_http::withheld::HEADERS;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::cassette::FAILURES;
use crate::credentials::TELLING;
use crate::json::{NAMED, NAMING};
use crate::marker::MOST_MARKER_CHARS;
use crate::scrub::{COMPRESSED_MAGIC, COMPRESSED_TYPES, KEPT, MOST_BODY_BYTES, SHORTEST_FROM_URL};
use crate::{Limits, VERSION, Wanted};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "COMPRESSED_MAGIC": COMPRESSED_MAGIC
                .iter()
                .map(|magic| magic.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>())
                .map(|pairs| pairs.concat())
                .collect::<Vec<_>>(),
            "COMPRESSED_TYPES": COMPRESSED_TYPES,
            "FAILURES": FAILURES.map(UnansweredKind::name),
            "HEADERS": HEADERS,
            "KEPT": KEPT,
            "LIMITS": { "bytes": Limits::new().most_bytes() },
            "MOST_BODY_BYTES": MOST_BODY_BYTES,
            "MOST_MARKER_CHARS": MOST_MARKER_CHARS,
            "NAMED": NAMED,
            "NAMING": NAMING,
            "SHORTEST_FROM_URL": SHORTEST_FROM_URL,
            "TELLING": TELLING,
            "VERSION": VERSION,
            "WANTED": Wanted::ALL.map(|wanted| json!([wanted.name(), wanted.to_string()])),
        }))
        .unwrap();
}

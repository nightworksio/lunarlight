//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the limits a document is
//! read within where its caller sets none, the most bytes of a digest and
//! of a resource, the most bytes of an inbox's answer that are read, the
//! greatest count a collection states, what a delivery's name begins with,
//! and the label an RFC 9421 signature of a delivery travels under.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::inbox::NAME;
use crate::outbox::{LABEL, MOST_ANSWER_BYTES};
use crate::webfinger::MOST_RESOURCE;
use crate::{Limits, MOST_COUNT, MOST_DIGEST};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "LABEL": LABEL,
            "LIMITS": {
                "bytes": limits.most_bytes(),
                "depth": limits.most_depth(),
            },
            "MOST_ANSWER_BYTES": MOST_ANSWER_BYTES,
            "MOST_COUNT": MOST_COUNT,
            "MOST_DIGEST": MOST_DIGEST,
            "MOST_RESOURCE": MOST_RESOURCE,
            "NAME": NAME,
        }))
        .unwrap();
}

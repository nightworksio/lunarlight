//! The bounds and the kinds the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: each kind with
//! what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Error, Limits, MOST_BYTES, MOST_PRODUCT, MOST_SLOT};

#[test]
fn the_tables_are_the_constants() {
    // A glob too long, and a slot's text too long, are said with a length
    // and a bound, and a slot of an unknown form with where it is, which
    // the twins write into the same words.
    let kinds = [
        Error::TooLong {
            length: 5000,
            most: 4096,
        },
        Error::Absolute,
        Error::Parent,
        Error::Backslash,
        Error::Unclosed,
        Error::Backward,
        Error::UnknownForm { at: 4 },
        Error::Unfilled,
        Error::Slash,
        Error::SlotTooLong {
            length: 300,
            most: 255,
        },
        Error::Untaken,
    ]
    .map(|kind| json!([kind.kind(), kind.to_string()]));
    let limits = Limits::new();
    assert_eq!(
        (
            limits.most_bytes(),
            limits.most_product(),
            limits.most_slot()
        ),
        (MOST_BYTES, MOST_PRODUCT, MOST_SLOT)
    );
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "KINDS": kinds,
            "LIMITS": {
                "bytes": limits.most_bytes(),
                "product": limits.most_product(),
                "slot": limits.most_slot(),
            },
        }))
        .unwrap();
}

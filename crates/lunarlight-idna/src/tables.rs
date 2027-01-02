//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: what an A-label starts
//! with, the version of Unicode, the most characters UTS #46 reads in a
//! label, and the bounds of a host's name with what each of its faults
//! says, so a name is refused in the same words in every language.

use lunarlight_testkit::every;
use lunarlight_testkit::tables::Tables;
use lunarlight_unicode::UNICODE;
use serde_json::json;

use crate::host::{Fault, MOST_BYTES, MOST_LABEL_BYTES};
use crate::{ACE, MOST_LABEL_CHARACTERS};

#[test]
fn the_tables_are_the_constants() {
    let faults = every!(Fault:
        Empty,
        TooLong,
        EmptyLabel,
        LabelTooLong,
        Character,
        Hyphen,
        Numeric,
    )
    .map(|fault| json!([fault.kind(), fault.to_string()]));
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ACE": ACE,
            "HOST": {
                "FAULTS": faults,
                "MOST_BYTES": MOST_BYTES,
                "MOST_LABEL_BYTES": MOST_LABEL_BYTES,
            },
            "MOST_LABEL_CHARACTERS": MOST_LABEL_CHARACTERS,
            "UNICODE": UNICODE,
        }))
        .unwrap();
}

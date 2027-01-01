//! The bounds and the kinds the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: each kind with
//! what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{DurationError, Limits, MOST_SECONDS, StopKind, TYPE, VOCABULARIES};

#[test]
fn the_tables_are_the_constants() {
    let kinds = DurationError::ALL.map(|error| json!([error.kind(), error.to_string()]));
    // Each stop says the limit it passed, which is 0 here.
    let stops = StopKind::ALL.map(|kind| json!([kind.name(), kind.to_string()]));
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "DURATION_KINDS": kinds,
            "LIMITS": {
                "depth": limits.most_depth(),
                "html_depth": limits.most_html_depth(),
                "page_bytes": limits.most_page_bytes(),
            },
            // A string: a JSON number past 2^53 is not read whole in
            // JavaScript or PHP.
            "MOST_SECONDS": MOST_SECONDS.to_string(),
            "STOP_KINDS": stops,
            "TYPE": TYPE,
            "VOCABULARIES": VOCABULARIES,
        }))
        .unwrap();
}

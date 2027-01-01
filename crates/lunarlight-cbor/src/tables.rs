//! The bounds and the kinds the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: each kind with
//! what it says, so a refusal reads the same in every language.

use lunarlight_testkit::every;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Limits, Reason};

#[test]
fn the_tables_are_the_constants() {
    let reasons = every!(
        Reason: TooLong { most: 0 },
        Truncated,
        Reserved,
        Indefinite,
        NotMinimal,
        Tag,
        Float,
        Simple,
        Utf8,
        Depth { most: 0 },
        Items { most: 0 },
        Unsorted,
        DuplicateKey,
        Trailing,
    );
    let kinds = reasons.map(|reason| json!([reason.kind(), reason.says()]));
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "KINDS": kinds,
            "LIMITS": {
                "bytes": limits.most_bytes(),
                "depth": limits.most_depth(),
                "items": limits.most_items(),
            },
        }))
        .unwrap();
}

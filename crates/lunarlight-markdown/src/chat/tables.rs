//! The faults of a profile, the marks it may hold and the default limits,
//! written into `tables.json` for a twin in another language to hold itself
//! to: each fault with what it says, and the characters a mark is made of,
//! which are what a twin would get wrong.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use super::held::{ASCII_MARKS, SYMBOLS};
use super::{LastResort, ProfileError};
use crate::Limits;

#[test]
fn the_tables_are_what_a_profile_is_held_to() {
    let faults = ProfileError::ALL.map(|fault| json!([fault.kind(), fault.to_string()]));
    let symbols = SYMBOLS.map(|range| [u32::from(*range.start()), u32::from(*range.end())]);
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ASCII_MARKS": ASCII_MARKS,
            "FAULTS": faults,
            "LAST_RESORTS": LastResort::ALL.map(LastResort::name),
            "LIMITS": {
                "bytes": limits.most_bytes(),
                "depth": limits.most_depth(),
            },
            "SYMBOLS": symbols,
        }))
        .unwrap();
}

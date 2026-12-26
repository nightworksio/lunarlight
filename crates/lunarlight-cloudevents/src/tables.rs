//! The names and the bounds the twins in other languages hold themselves
//! to, written into `tables.json` for their tests to read: each kind with
//! what it says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{
    BATCH_JSON, EVENT_JSON, HEADER_PREFIX, Kind, Limits, MOST_NAME_BYTES, Mode, SPEC_VERSION,
};

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    let modes = [Mode::Binary, Mode::Structured, Mode::Batched].map(Mode::name);
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "BATCH_JSON": BATCH_JSON,
            "EVENT_JSON": EVENT_JSON,
            "HEADER_PREFIX": HEADER_PREFIX,
            "KINDS": Kind::ALL.map(|kind| json!([kind.name(), kind.to_string()])),
            "MODES": modes,
            "MOST_BYTES": limits.most_bytes(),
            "MOST_DEPTH": limits.most_depth(),
            "MOST_EVENTS": limits.most_events(),
            "MOST_EXTENSIONS": limits.most_extensions(),
            "MOST_NAME_BYTES": MOST_NAME_BYTES,
            "SPEC_VERSION": SPEC_VERSION,
        }))
        .unwrap();
}

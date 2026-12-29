//! The kinds the HTML reader's twin in TypeScript refuses a page with,
//! written into `tables.json` for its tests to read: each kind with what it
//! says, so a refusal reads the same in every language.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::Kind;

#[test]
fn the_tables_are_the_constants() {
    // A kind that says a limit says the one it passed, which is 0 here.
    let kinds = [Kind::Syntax, Kind::TooDeep { limit: 0 }]
        .map(|kind| json!([kind.name(), kind.to_string()]));
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({ "HTML_KINDS": kinds }))
        .unwrap();
}

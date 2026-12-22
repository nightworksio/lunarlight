//! The names the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read: every measure a limit on a
//! text's length is counted in, in the order a vector names them.

use lunarlight_testkit::every;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::Measure;

#[test]
fn the_tables_are_the_constants() {
    // `ALL` is public, so it is held to the list that names every measure.
    let measures = every!(Measure: Bytes, Utf16, Chars, Graphemes);
    assert_eq!(Measure::ALL, measures);
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({ "MEASURES": measures.map(Measure::name) }))
        .unwrap();
}

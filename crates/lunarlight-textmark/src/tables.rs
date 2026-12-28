//! What the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Error, FaultKind, MOST_NAME};

#[test]
fn the_tables_are_the_constants() {
    let said = [Error::NoName, Error::NameTooLong, Error::PartOutOfPlace];
    let said: serde_json::Map<_, _> = said
        .into_iter()
        .map(|error| (error.kind().to_owned(), json!(error.to_string())))
        .collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ERRORS": said,
            "FAULT_KINDS": FaultKind::ALL.map(FaultKind::name),
            "MOST_NAME": MOST_NAME,
        }))
        .unwrap();
}

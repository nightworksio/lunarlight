//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the languages, casings and
//! places by their names, in the order of those names, how a level of each
//! language is indented where nothing else is asked for, and what a
//! generator names and writes where it is asked for nothing.

use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value, json};

use crate::generate::{HEADER, NAMESPACE, ROOT};
use crate::{Casing, Indent, Language, Place};

#[test]
fn the_tables_are_the_constants() {
    let indents: Map<String, Value> = Language::ALL
        .into_iter()
        .map(|language| {
            let indent = match language.indent() {
                Indent::Spaces(spaces) => json!(spaces),
                Indent::Tab => json!("tab"),
            };
            (language.name().to_owned(), indent)
        })
        .collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "LANGUAGES": Language::ALL.map(Language::name),
            "CASINGS": Casing::ALL.map(Casing::name),
            "PLACES": Place::ALL.map(Place::name),
            "INDENTS": indents,
            "HEADER": HEADER,
            "ROOT": ROOT,
            "NAMESPACE": NAMESPACE,
        }))
        .unwrap();
}

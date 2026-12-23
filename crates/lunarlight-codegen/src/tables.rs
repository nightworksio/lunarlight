//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the languages, casings and
//! places by their names, in the order of those names, how a level of each
//! language is indented where nothing else is asked for, what a
//! generator names and writes where it is asked for nothing, every word
//! each language keeps from each place, what a scope of names holds and
//! where it folds case, the marks a text loses its meaning by in a doc
//! comment, the width each `format` of a whole number names, and the widths
//! the files of each language are laid out by.

use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value, json};

use crate::doc::{ESCAPED, NAMED, START};
use crate::generate::{HEADER, LAYOUT, NAMESPACE, ROOT};
use crate::{Casing, Indent, Language, Place, Scope, WIDTHS};

/// `indent` as the tables write it: a count of spaces, or `tab`.
fn written(indent: Indent) -> Value {
    match indent {
        Indent::Spaces(spaces) => json!(spaces),
        Indent::Tab => json!("tab"),
    }
}

#[test]
fn the_tables_are_the_constants() {
    let indents: Map<String, Value> = Language::ALL
        .into_iter()
        .map(|language| (language.name().to_owned(), written(language.indent())))
        .collect();
    let reserved: Map<String, Value> = Language::ALL
        .into_iter()
        .map(|language| {
            let places: Map<String, Value> = Place::ALL
                .into_iter()
                .map(|place| (place.name().to_owned(), json!(language.reserved(place))))
                .collect();
            (language.name().to_owned(), Value::Object(places))
        })
        .collect();
    let mut folded = Vec::new();
    for language in Language::ALL {
        for place in Place::ALL {
            if Scope::new(language, place).folds() {
                folded.push(json!([language.name(), place.name()]));
            }
        }
    }
    let named: Map<String, Value> = NAMED
        .into_iter()
        .map(|(mark, entity)| (mark.to_string(), json!(entity)))
        .collect();
    let layout: Map<String, Value> = LAYOUT
        .into_iter()
        .map(|(name, width)| (name.to_owned(), json!(width)))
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
            "RESERVED": reserved,
            "LAYOUT": layout,
            "INERT": {
                "ESCAPED": ESCAPED.map(String::from),
                "NAMED": named,
                "START": START.map(String::from),
            },
            "SCOPE": {
                "NAMES": Scope::NAMES,
                "LENGTH": Scope::LENGTH,
                "FOLDED": folded,
            },
            "WIDTHS": WIDTHS.map(|(format, held)| json!([format, held])),
        }))
        .unwrap();
}

#[test]
fn an_indent_of_a_tab_is_written_by_its_name() {
    // No language indents with a tab where nothing else is asked for, but
    // a table that held one would name it.
    assert_eq!(written(Indent::Tab), json!("tab"));
    assert_eq!(written(Indent::Spaces(2)), json!(2));
}

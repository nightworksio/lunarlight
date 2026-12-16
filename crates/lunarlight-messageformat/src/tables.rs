//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the kinds of error an
//! application's function answers with, and the bounds a message, what it
//! is formatted with and a gettext expression are held to.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Formatter, FunctionErrorKind, Message, PluralForms};

#[test]
fn the_tables_are_the_constants() {
    let kinds: Vec<&str> = FunctionErrorKind::ALL
        .iter()
        .map(|kind| kind.name())
        .collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "FUNCTION_ERROR_KINDS": kinds,
            "MESSAGE_MOST_BYTES": Message::MOST_BYTES,
            "MESSAGE_MOST_DEPTH": Message::MOST_DEPTH,
            "FORMATTER_MOST_BYTES": Formatter::MOST_BYTES,
            "FORMATTER_MOST_CALLS": Formatter::MOST_CALLS,
            "PLURAL_FORMS_MOST_BYTES": PluralForms::MOST_BYTES,
            "PLURAL_FORMS_MOST_NODES": PluralForms::MOST_NODES,
            "PLURAL_FORMS_MOST_DEPTH": PluralForms::MOST_DEPTH,
            "PLURAL_FORMS_MOST_FORMS": PluralForms::MOST_FORMS,
            "PLURAL_FORMS_EVALUATED_DEPTH": PluralForms::EVALUATED_DEPTH,
        }))
        .unwrap();
}

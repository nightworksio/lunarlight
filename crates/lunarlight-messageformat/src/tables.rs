//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the kinds of error an
//! application's function answers with, what should be where a syntax error
//! is, the bounds a message, what it is formatted with and a gettext
//! expression are held to, and what a pseudo-localised message is written
//! with.

use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value, json};

use crate::{
    Expected, Formatter, FunctionErrorKind, Message, PluralForms, PluralFormsExpected, Pseudo,
    PseudoPreset,
};

/// The options of every preset, under its name.
fn presets() -> Value {
    let presets = PseudoPreset::ALL.into_iter().map(|preset| {
        let pseudo = Pseudo::preset(preset);
        let options = json!({
            "accents": pseudo.accents(),
            "share": pseudo.share(),
            "open": pseudo.open(),
            "close": pseudo.close(),
        });
        (preset.name().to_owned(), options)
    });
    Value::Object(presets.collect::<Map<_, _>>())
}

#[test]
fn the_tables_are_the_constants() {
    let kinds: Vec<&str> = FunctionErrorKind::ALL
        .iter()
        .map(|kind| kind.name())
        .collect();
    let expected = Expected::ALL.map(|one| json!([one.name(), one.to_string()]));
    let forms_expected = PluralFormsExpected::ALL.map(|one| json!([one.name(), one.to_string()]));
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "EXPECTED": expected,
            "FUNCTION_ERROR_KINDS": kinds,
            "MESSAGE_MOST_BYTES": Message::MOST_BYTES,
            "MESSAGE_MOST_DEPTH": Message::MOST_DEPTH,
            "FORMATTER_MOST_BYTES": Formatter::MOST_BYTES,
            "FORMATTER_MOST_CALLS": Formatter::MOST_CALLS,
            "PLURAL_FORMS_MOST_BYTES": PluralForms::MOST_BYTES,
            "PLURAL_FORMS_MOST_NODES": PluralForms::MOST_NODES,
            "PLURAL_FORMS_MOST_DEPTH": PluralForms::MOST_DEPTH,
            "PLURAL_FORMS_MOST_FORMS": PluralForms::MOST_FORMS,
            "PLURAL_FORMS_EXPECTED": forms_expected,
            "PLURAL_FORMS_EVALUATED_DEPTH": PluralForms::EVALUATED_DEPTH,
            "PSEUDO_BRACKET_REFUSED": Pseudo::BRACKET_REFUSED,
            "PSEUDO_FILLER": Pseudo::FILLER,
            "PSEUDO_LOWER": Pseudo::LOWER,
            "PSEUDO_UPPER": Pseudo::UPPER,
            "PSEUDO_MOST_BRACKET_BYTES": Pseudo::MOST_BRACKET_BYTES,
            "PSEUDO_MOST_SHARE": Pseudo::MOST_SHARE,
            "PSEUDO_PRESETS": presets(),
        }))
        .unwrap();
}

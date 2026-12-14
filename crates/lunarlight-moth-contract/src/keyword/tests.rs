use lunarlight_json::{Options, parse};

use super::*;

/// The `$ref` and `$id` of the schema `text`, each by its name and its
/// value, in the order of the text.
fn found(text: &str) -> Vec<(String, String)> {
    let document = parse(text, &Options::new()).unwrap();
    let mut found: Vec<(usize, String, String)> = identifiers(document.root())
        .into_iter()
        .map(|node| {
            let value = node.as_str().unwrap_or_default().to_owned();
            (node.span().start, node.name().to_owned(), value)
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .map(|(_, name, value)| (name, value))
        .collect()
}

#[test]
fn each_reference_and_id_of_a_schema_within_is_found() {
    let text = r##"{
        "$id": "a",
        "properties": {"b": {"$ref": "#/b"}, "$ref": {"type": "string"}},
        "$defs": {"c": {"$id": "c"}},
        "items": {"$ref": "#/d"},
        "allOf": [{"$ref": "#/e"}, true],
        "patternProperties": {"^f": {"$ref": "#/f"}},
        "dependentSchemas": {"g": {"$ref": "#/g"}}
    }"##;
    let pair = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    assert_eq!(
        found(text),
        [
            pair("$id", "a"),
            pair("$ref", "#/b"),
            pair("$id", "c"),
            pair("$ref", "#/d"),
            pair("$ref", "#/e"),
            pair("$ref", "#/f"),
            pair("$ref", "#/g"),
        ]
    );
}

#[test]
fn the_data_a_schema_holds_is_passed_over() {
    let text = r##"{
        "const": {"$ref": "#/a"},
        "default": {"$id": "b"},
        "enum": [{"$ref": "#/c"}],
        "examples": [{"$ref": "#/d"}],
        "properties": {"default": {"$ref": "#/e"}}
    }"##;
    assert_eq!(found(text), [("$ref".to_owned(), "#/e".to_owned())]);
    assert_eq!(found("true"), Vec::<(String, String)>::new());
}

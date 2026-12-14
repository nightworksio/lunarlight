use super::*;
use crate::{Limits, Schema};

/// The error reading `documents` gives, the first of them the entry.
fn refused(documents: &[(&str, &str)]) -> Error {
    let entry = documents.first().map_or("", |(name, _)| *name);
    Schema::read_all(entry, documents, &Limits::new()).unwrap_err()
}

/// Its kind, document, place and keyword, as a vector writes them.
fn said(error: &Error) -> (&'static str, Option<&str>, &str, Option<&str>) {
    (error.kind(), error.document(), error.at(), error.keyword())
}

/// Where checking `value` against the schema the documents are fails.
fn fails_at(documents: &[(&str, &str)], value: &str) -> Option<(String, String)> {
    let entry = documents.first().map_or("", |(name, _)| *name);
    let schema = Schema::read_all(entry, documents, &Limits::new()).unwrap();
    schema
        .check(value)
        .unwrap()
        .map(|failure| (failure.document().to_owned(), failure.at().to_owned()))
}

#[test]
fn a_document_is_reached_by_its_name_resolved_against_one_base() {
    assert_eq!(uri_of(""), "lunarlight:/");
    assert_eq!(uri_of("defs/Panel.json"), "lunarlight:/defs/Panel.json");
    assert_eq!(uri_of("./a.json"), "lunarlight:/a.json");
    assert_eq!(
        uri_of("https://example.com/a.json#x"),
        "https://example.com/a.json"
    );
}

#[test]
fn an_anchor_is_a_letter_or_an_underscore_then_name_characters() {
    for name in ["a", "_", "foo", "_a-b.c9", "A1"] {
        assert!(is_anchor(name), "{name}");
    }
    for name in ["", "1a", "-a", ".a", "a b", "#a", "a/b", "é"] {
        assert!(!is_anchor(name), "{name}");
    }
}

#[test]
fn a_path_is_resolved_against_the_document_that_writes_it() {
    let documents = [
        ("main.json", r#"{"$ref": "defs/Panel.json"}"#),
        ("defs/Panel.json", r#"{"$ref": "../Code.json"}"#),
        ("Code.json", r#"{"type": "integer"}"#),
    ];
    assert_eq!(fails_at(&documents, "1"), None);
    assert_eq!(
        fails_at(&documents, "1.5"),
        Some(("Code.json".to_owned(), "/type".to_owned()))
    );
}

#[test]
fn an_anchor_and_a_pointer_name_a_schema_within_a_document() {
    let anchored = [(
        "",
        r##"{"$defs": {"a": {"$anchor": "here", "type": "string"}}, "$ref": "#here"}"##,
    )];
    assert_eq!(fails_at(&anchored, r#""x""#), None);
    assert_eq!(
        fails_at(&anchored, "1"),
        Some((String::new(), "/$defs/a/type".to_owned()))
    );
    let escaped = [(
        "",
        r##"{"$defs": {"a b": {"type": "null"}, "c/d": {"type": "null"}}, "allOf": [{"$ref": "#/$defs/a%20b"}, {"$ref": "#/$defs/c~1d"}]}"##,
    )];
    assert_eq!(fails_at(&escaped, "null"), None);
    assert_eq!(
        fails_at(&escaped, "1"),
        Some((String::new(), "/$defs/a b/type".to_owned()))
    );
}

#[test]
fn an_id_is_a_base_and_a_name_of_its_own() {
    let documents = [(
        "",
        r##"{
            "$defs": {"x": {"$id": "https://example.com/x.json", "$defs": {"n": {"type": "null"}}}},
            "$ref": "https://example.com/x.json#/$defs/n"
        }"##,
    )];
    assert_eq!(fails_at(&documents, "null"), None);
    assert_eq!(
        fails_at(&documents, "1"),
        Some((String::new(), "/$defs/x/$defs/n/type".to_owned()))
    );
    let relative = [(
        "",
        r#"{
            "$defs": {
                "x": {"$id": "nested/x.json", "$ref": "y.json"},
                "y": {"$id": "nested/y.json", "type": "string"}
            },
            "$ref": "nested/x.json"
        }"#,
    )];
    assert_eq!(
        fails_at(&relative, "1"),
        Some((String::new(), "/$defs/y/type".to_owned()))
    );
}

#[test]
fn a_document_may_be_handed_over_under_its_own_id() {
    let documents = [
        ("main.json", r#"{"$ref": "https://example.com/pet.json"}"#),
        (
            "https://example.com/pet.json",
            r#"{"$id": "https://example.com/pet.json", "type": "string"}"#,
        ),
    ];
    assert_eq!(fails_at(&documents, r#""a""#), None);
    assert_eq!(
        fails_at(&documents, "1"),
        Some((
            "https://example.com/pet.json".to_owned(),
            "/type".to_owned()
        ))
    );
    let named = [("pet.json", r#"{"$id": "pet.json", "type": "null"}"#)];
    assert_eq!(fails_at(&named, "null"), None);
    // Another schema's URI is still a second name for it.
    let error = refused(&[("a.json", "{}"), ("b.json", r#"{"$id": "a.json"}"#)]);
    assert_eq!(
        said(&error),
        ("duplicate", Some("b.json"), "/$id", Some("$id"))
    );
}

#[test]
fn a_reference_to_what_was_not_handed_over_is_remote() {
    let error = refused(&[("", r#"{"$ref": "other.json"}"#)]);
    assert_eq!(said(&error), ("remote", Some(""), "/$ref", Some("$ref")));
    let error = refused(&[(
        "",
        r#"{"properties": {"a": {"$ref": "https://example.com/a.json"}}}"#,
    )]);
    assert_eq!(
        said(&error),
        ("remote", Some(""), "/properties/a/$ref", Some("$ref"))
    );
}

#[test]
fn a_reference_to_no_schema_of_a_document_is_unresolved() {
    for reference in [
        "#/nothing",
        "#/properties",
        "#nowhere",
        "#/$defs/a/0",
        "#%ZZ",
    ] {
        let schema =
            format!(r#"{{"$defs": {{"a": {{}}}}, "properties": {{}}, "$ref": "{reference}"}}"#);
        let error = refused(&[("", &schema)]);
        assert_eq!(
            said(&error),
            ("unresolved", Some(""), "/$ref", Some("$ref")),
            "{reference}"
        );
    }
}

#[test]
fn one_uri_given_twice_is_refused_where_it_is_given_the_second_time() {
    let error = refused(&[("a.json", "{}"), ("./a.json", "{}")]);
    assert_eq!(said(&error), ("duplicate", Some("./a.json"), "", None));
    let error = refused(&[(
        "",
        r#"{"$defs": {"x": {"$id": "x.json"}, "y": {"$id": "x.json"}}}"#,
    )]);
    assert_eq!(
        said(&error),
        ("duplicate", Some(""), "/$defs/y/$id", Some("$id"))
    );
    let error = refused(&[(
        "",
        r#"{"$defs": {"a": {"$anchor": "it"}, "b": {"$anchor": "it"}}}"#,
    )]);
    assert_eq!(
        said(&error),
        ("duplicate", Some(""), "/$defs/b/$anchor", Some("$anchor"))
    );
}

#[test]
fn a_key_given_twice_is_refused_at_the_one_that_hides_the_other() {
    let error = refused(&[("", r#"{"type": "string", "type": "number"}"#)]);
    assert_eq!(said(&error), ("duplicate", Some(""), "/type", Some("type")));
    let error = refused(&[("", r#"{"properties": {"a": {}, "a": {}}}"#)]);
    assert_eq!(
        said(&error),
        ("duplicate", Some(""), "/properties/a", Some("properties"))
    );
}

#[test]
fn a_keyword_not_taken_is_refused_wherever_it_is() {
    for (schema, at, keyword) in [
        (r#"{"minimun": 0}"#, "/minimun", "minimun"),
        (
            r#"{"properties": {"a": {"unevaluatedProperties": false}}}"#,
            "/properties/a/unevaluatedProperties",
            "unevaluatedProperties",
        ),
        (
            r#"{"$defs": {"unused": {"definitions": {}}}}"#,
            "/$defs/unused/definitions",
            "definitions",
        ),
        (r#"{"items": [{}]}"#, "/items", "items"),
    ] {
        let error = refused(&[("", schema)]);
        let kind = if keyword == "items" {
            "invalid"
        } else {
            "untaken"
        };
        assert_eq!(
            said(&error),
            (kind, Some(""), at, Some(keyword)),
            "{schema}"
        );
    }
}

#[test]
fn what_a_keyword_holds_as_data_is_not_read_as_a_schema() {
    for schema in [
        r#"{"const": {"minimun": 1}}"#,
        r#"{"enum": [{"$ref": "nowhere.json"}]}"#,
        r##"{"default": {"$id": "#x"}}"##,
        r#"{"examples": [{"type": "nothing"}]}"#,
        r#"{"properties": {"minimun": {}, "$ref": {}}}"#,
    ] {
        assert!(Schema::read(schema).is_ok(), "{schema}");
    }
}

#[test]
fn a_place_that_holds_schemas_holds_nothing_else() {
    for (schema, at, keyword) in [
        (r#"{"items": 1}"#, "/items", "items"),
        (r#"{"allOf": []}"#, "/allOf", "allOf"),
        (r#"{"anyOf": {}}"#, "/anyOf", "anyOf"),
        (r#"{"properties": []}"#, "/properties", "properties"),
        (
            r#"{"properties": {"a": null}}"#,
            "/properties/a",
            "properties",
        ),
        (r#"{"$defs": {"a": "b"}}"#, "/$defs/a", "$defs"),
    ] {
        let error = refused(&[("", schema)]);
        assert_eq!(
            said(&error),
            ("invalid", Some(""), at, Some(keyword)),
            "{schema}"
        );
    }
    let error = refused(&[("", "1")]);
    assert_eq!(said(&error), ("invalid", Some(""), "", None));
}

#[test]
fn an_id_is_a_uri_with_no_fragment_and_an_anchor_a_name() {
    for (schema, at, keyword) in [
        (r##"{"$id": "a.json#x"}"##, "/$id", "$id"),
        (r#"{"$id": 1}"#, "/$id", "$id"),
        (r#"{"$anchor": "1a"}"#, "/$anchor", "$anchor"),
        (r#"{"$schema": 1}"#, "/$schema", "$schema"),
    ] {
        let error = refused(&[("", schema)]);
        assert_eq!(
            said(&error),
            ("invalid", Some(""), at, Some(keyword)),
            "{schema}"
        );
    }
    assert!(Schema::read(r##"{"$id": "a.json#"}"##).is_ok());
}

#[test]
fn the_dialect_is_2020_12_with_or_without_an_empty_fragment() {
    for dialect in [DIALECT, "https://json-schema.org/draft/2020-12/schema#"] {
        let schema = format!(r#"{{"$schema": "{dialect}"}}"#);
        assert!(Schema::read(&schema).is_ok(), "{dialect}");
    }
    for dialect in [
        "http://json-schema.org/draft-07/schema#",
        "https://json-schema.org/draft/2019-09/schema",
        "https://json-schema.org/draft/2020-12/schema#x",
    ] {
        let schema = format!(r#"{{"properties": {{"a": {{"$schema": "{dialect}"}}}}}}"#);
        let error = refused(&[("", &schema)]);
        assert_eq!(
            said(&error),
            (
                "dialect",
                Some(""),
                "/properties/a/$schema",
                Some("$schema")
            ),
            "{dialect}"
        );
    }
}

#[test]
fn more_schemas_than_the_limits_take_are_refused_at_the_first_past_them() {
    let limits = Limits::new().schemas(2);
    let error = Schema::read_all("", &[("", r#"{"items": {"items": {}}}"#)], &limits).unwrap_err();
    assert_eq!(said(&error), ("too_large", Some(""), "/items/items", None));
}

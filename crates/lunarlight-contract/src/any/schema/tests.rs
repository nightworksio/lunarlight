use lunarlight_json::{Options, parse};

use super::*;
use crate::Limits;

/// What a schema is written again as: its text, each part skipped as its
/// reason and its place, the components it names, and the place of the
/// reference it holds to none.
struct Written {
    text: String,
    skipped: Vec<String>,
    names: Vec<String>,
    broken: Option<String>,
}

/// The schema `schema` written again, as one of `OpenAPI` 3.0 where `old`.
fn written(old: bool, schema: &str) -> Written {
    let document = parse(schema, &Options::new()).unwrap();
    let mut skips = Skips::new(Limits::new());
    let mut writer = Writer {
        old,
        latest: None,
        skips: &mut skips,
        names: Vec::new(),
        broken: None,
    };
    let mut text = String::new();
    writer.schema(document.root(), &mut text);
    let names = writer.names;
    let broken = writer.broken.map(|node| node.pointer().to_string());
    let skipped = skips
        .listed()
        .unwrap()
        .iter()
        .map(|part| format!("{} {}", part.kind(), part.at()))
        .collect();
    Written {
        text,
        skipped,
        names,
        broken,
    }
}

/// The schema `schema` of 3.0 written again, which skips nothing.
fn translated(schema: &str) -> String {
    let written = written(true, schema);
    assert_eq!(written.skipped, Vec::<String>::new(), "{schema}");
    written.text
}

#[test]
fn a_nullable_type_of_3_0_is_a_list_of_it_and_null() {
    assert_eq!(
        translated(r#"{"type": "string", "nullable": true}"#),
        r#"{"type":["string","null"]}"#
    );
    assert_eq!(
        translated(r#"{"nullable": true, "type": "integer", "minimum": 1}"#),
        r#"{"type":["integer","null"],"minimum":1}"#
    );
}

#[test]
fn a_type_of_3_0_that_is_not_nullable_stays_as_it_is() {
    assert_eq!(
        translated(r#"{"type": "string", "nullable": false}"#),
        r#"{"type":"string"}"#
    );
}

#[test]
fn a_nullable_schema_of_no_type_is_any_of_itself_and_null() {
    assert_eq!(
        translated(r#"{"nullable": true, "enum": ["a", "b"]}"#),
        r#"{"anyOf":[{"enum":["a","b"]},{"type":"null"}]}"#
    );
    assert_eq!(
        translated(r##"{"allOf": [{"$ref": "#/components/schemas/Note"}], "nullable": true}"##),
        r##"{"anyOf":[{"allOf":[{"$ref":"#/$defs/Note"}]},{"type":"null"}]}"##
    );
}

#[test]
fn a_nullable_schema_whose_type_is_no_one_name_keeps_its_type() {
    assert_eq!(
        translated(r#"{"nullable": true, "type": ["string"]}"#),
        r#"{"anyOf":[{"type":["string"]},{"type":"null"}]}"#
    );
}

#[test]
fn nullable_is_no_keyword_of_3_1() {
    let written = written(false, r#"{"type": "string", "nullable": true}"#);
    assert_eq!(written.text, r#"{"type":"string"}"#);
    assert_eq!(written.skipped, ["keyword /nullable"]);
}

#[test]
fn nullable_that_is_no_flag_is_listed() {
    let written = written(true, r#"{"type": "string", "nullable": "yes"}"#);
    assert_eq!(written.text, r#"{"type":"string"}"#);
    assert_eq!(written.skipped, ["keyword /nullable"]);
}

#[test]
fn a_binary_format_of_3_0_is_a_media_type_and_a_byte_format_an_encoding() {
    assert_eq!(
        translated(r#"{"type": "string", "format": "binary"}"#),
        r#"{"type":"string","contentMediaType":"application/octet-stream"}"#
    );
    assert_eq!(
        translated(r#"{"type": "string", "format": "byte"}"#),
        r#"{"type":"string","contentEncoding":"base64"}"#
    );
    assert_eq!(
        translated(r#"{"type": "string", "format": "date"}"#),
        r#"{"type":"string","format":"date"}"#
    );
}

#[test]
fn a_format_stays_beside_the_keyword_it_would_be_written_as() {
    assert_eq!(
        translated(r#"{"format": "binary", "contentMediaType": "image/png"}"#),
        r#"{"format":"binary","contentMediaType":"image/png"}"#
    );
    assert_eq!(
        translated(r#"{"format": "byte", "contentEncoding": "base32"}"#),
        r#"{"format":"byte","contentEncoding":"base32"}"#
    );
}

#[test]
fn a_format_of_3_1_stays_as_it_is() {
    let written = written(false, r#"{"type": "string", "format": "binary"}"#);
    assert_eq!(written.text, r#"{"type":"string","format":"binary"}"#);
    assert_eq!(written.skipped, Vec::<String>::new());
}

#[test]
fn an_exclusive_bound_of_3_0_is_the_number_it_stands_beside() {
    assert_eq!(
        translated(
            r#"{"minimum": 0, "exclusiveMinimum": true, "maximum": 1.50, "exclusiveMaximum": true}"#
        ),
        r#"{"exclusiveMinimum":0,"exclusiveMaximum":1.50}"#
    );
    assert_eq!(
        translated(r#"{"exclusiveMinimum": true, "minimum": 2}"#),
        r#"{"exclusiveMinimum":2}"#
    );
}

#[test]
fn a_bound_of_3_0_that_is_not_exclusive_stays_as_it_is() {
    assert_eq!(
        translated(
            r#"{"minimum": 0, "exclusiveMinimum": false, "maximum": 9, "exclusiveMaximum": false}"#
        ),
        r#"{"minimum":0,"maximum":9}"#
    );
    assert_eq!(
        translated(r#"{"exclusiveMinimum": true, "exclusiveMaximum": true}"#),
        "{}"
    );
}

#[test]
fn an_exclusive_bound_of_3_1_is_a_number_already() {
    let written = written(false, r#"{"minimum": 0, "exclusiveMinimum": 1}"#);
    assert_eq!(written.text, r#"{"minimum":0,"exclusiveMinimum":1}"#);
    assert_eq!(written.skipped, Vec::<String>::new());
}

#[test]
fn an_exclusive_bound_is_translated_only_where_it_is_a_flag_of_3_0() {
    assert_eq!(
        translated(r#"{"minimum": 0, "exclusiveMinimum": 1, "maximum": 9, "exclusiveMaximum": 8}"#),
        r#"{"minimum":0,"exclusiveMinimum":1,"maximum":9,"exclusiveMaximum":8}"#
    );
    let new = written(
        false,
        r#"{"minimum": 0, "exclusiveMinimum": true, "maximum": 9, "exclusiveMaximum": true}"#,
    );
    assert_eq!(
        new.text,
        r#"{"minimum":0,"exclusiveMinimum":true,"maximum":9,"exclusiveMaximum":true}"#
    );
}

#[test]
fn an_example_is_examples_of_that_one_value() {
    assert_eq!(
        translated(r#"{"type": "string", "example": "Buy milk"}"#),
        r#"{"type":"string","examples":["Buy milk"]}"#
    );
    let written = written(false, r#"{"example": {"a": [1, 2]}}"#);
    assert_eq!(written.text, r#"{"examples":[{"a":[1,2]}]}"#);
    assert_eq!(written.skipped, Vec::<String>::new());
}

#[test]
fn an_example_beside_examples_is_listed() {
    let written = written(false, r#"{"example": 1, "examples": [2]}"#);
    assert_eq!(written.text, r#"{"examples":[2]}"#);
    assert_eq!(written.skipped, ["keyword /example"]);
}

#[test]
fn what_stands_beside_a_reference_of_3_0_is_listed_and_left_out() {
    let written = written(
        true,
        r##"{"description": "A note.", "$ref": "#/components/schemas/Note", "nullable": true}"##,
    );
    assert_eq!(written.text, r##"{"$ref":"#/$defs/Note"}"##);
    assert_eq!(
        written.skipped,
        ["keyword /description", "keyword /nullable"]
    );
    assert_eq!(written.names, ["Note"]);
}

#[test]
fn what_stands_beside_a_reference_of_3_1_is_kept() {
    let written = written(
        false,
        r##"{"description": "A note.", "$ref": "#/components/schemas/Note"}"##,
    );
    assert_eq!(
        written.text,
        r##"{"description":"A note.","$ref":"#/$defs/Note"}"##
    );
    assert_eq!(written.skipped, Vec::<String>::new());
}

#[test]
fn a_keyword_2020_12_does_not_have_is_listed_and_left_out() {
    let written = written(
        false,
        r#"{"type": "object", "discriminator": {"propertyName": "kind"}, "x-go-type": "Note", "xml": {}}"#,
    );
    assert_eq!(written.text, r#"{"type":"object"}"#);
    assert_eq!(
        written.skipped,
        [
            "keyword /discriminator",
            "keyword /x-go-type",
            "keyword /xml"
        ]
    );
}

#[test]
fn a_keyword_that_parts_a_type_from_its_document_is_listed_and_left_out() {
    let written = written(
        false,
        r#"{"$id": "https://notes.example/note", "$defs": {"Part": {}}, "type": "object"}"#,
    );
    assert_eq!(written.text, r#"{"type":"object"}"#);
    assert_eq!(written.skipped, ["keyword /$id", "keyword /$defs"]);
}

#[test]
fn a_keyword_left_out_leaves_no_comma_where_it_was() {
    let first = written(false, r#"{"xml": {}, "type": "object"}"#);
    assert_eq!(first.text, r#"{"type":"object"}"#);
    let last = written(false, r#"{"type": "object", "xml": {}}"#);
    assert_eq!(last.text, r#"{"type":"object"}"#);
    let only = written(false, r#"{"xml": {}}"#);
    assert_eq!(only.text, "{}");
}

#[test]
fn each_schema_a_keyword_holds_is_written_again() {
    let old = r#"{
        "properties": {"a": {"type": "string", "nullable": true}},
        "items": {"format": "binary"},
        "allOf": [{"example": 1}, {"xml": {}}],
        "additionalProperties": false
    }"#;
    let written = written(true, old);
    assert_eq!(
        written.text,
        concat!(
            r#"{"properties":{"a":{"type":["string","null"]}},"#,
            r#""items":{"contentMediaType":"application/octet-stream"},"#,
            r#""allOf":[{"examples":[1]},{}],"additionalProperties":false}"#
        )
    );
    assert_eq!(written.skipped, ["keyword /allOf/1/xml"]);
}

#[test]
fn a_property_named_as_a_keyword_is_a_property() {
    let schema = r#"{"properties": {"example": {"type": "string"}, "nullable": {"type": "boolean"}, "xml": {}}}"#;
    assert_eq!(
        translated(schema),
        r#"{"properties":{"example":{"type":"string"},"nullable":{"type":"boolean"},"xml":{}}}"#
    );
}

#[test]
fn what_a_keyword_holds_as_data_is_written_as_it_reads() {
    let schema = r##"{
        "enum": [ "a\u0041", { "$ref": "#/components/schemas/Note", "nullable": true }, null, 1e3 ],
        "default": { "xml": [ true ], "a": { "nullable": true } }
    }"##;
    let written = written(true, schema);
    assert_eq!(
        written.text,
        r##"{"enum":["aA",{"$ref":"#/components/schemas/Note","nullable":true},null,1e3],"default":{"xml":[true],"a":{"nullable":true}}}"##
    );
    assert_eq!(written.skipped, Vec::<String>::new());
    assert_eq!(written.names, Vec::<String>::new());
}

#[test]
fn a_keyword_that_holds_what_is_no_schema_is_written_as_it_is() {
    let written = written(
        false,
        r#"{"allOf": {"a": 1}, "properties": [1], "items": 3}"#,
    );
    assert_eq!(
        written.text,
        r#"{"allOf":{"a":1},"properties":[1],"items":3}"#
    );
}

#[test]
fn a_schema_that_is_no_object_is_written_as_it_is() {
    assert_eq!(written(false, "true").text, "true");
    assert_eq!(written(true, "false").text, "false");
    assert_eq!(written(true, r#"[ "a" ]"#).text, r#"["a"]"#);
}

#[test]
fn a_reference_to_a_component_names_the_type_of_the_contract() {
    let written = written(
        false,
        r##"{"properties": {"a": {"$ref": "#/components/schemas/A~1B~01"}, "b": {"$ref": "#/components/schemas/C/properties/d"}}}"##,
    );
    assert_eq!(
        written.text,
        r##"{"properties":{"a":{"$ref":"#/$defs/A~1B~01"},"b":{"$ref":"#/$defs/C/properties/d"}}}"##
    );
    assert_eq!(written.names, ["A/B~1", "C"]);
    assert_eq!(written.broken, None);
}

#[test]
fn a_reference_to_no_component_is_kept_and_said() {
    for to in [
        "https://notes.example/note.json",
        "other.json#/components/schemas/Note",
        "#/components/schemas/",
        "#/components/parameters/Limit",
        "#",
    ] {
        let schema = format!(r#"{{"items": {{"$ref": "{to}"}}}}"#);
        let written = written(false, &schema);
        assert_eq!(written.text, format!(r#"{{"items":{{"$ref":"{to}"}}}}"#));
        assert_eq!(written.broken.as_deref(), Some("/items/$ref"), "{to}");
        assert_eq!(written.names, Vec::<String>::new());
    }
}

#[test]
fn the_first_reference_to_no_component_is_the_one_said() {
    let written = written(
        true,
        r#"{"allOf": [{"$ref": "a.json"}, {"$ref": "b.json"}, {"$ref": 3}]}"#,
    );
    assert_eq!(written.broken.as_deref(), Some("/allOf/0/$ref"));
    assert_eq!(
        written.text,
        r#"{"allOf":[{"$ref":"a.json"},{"$ref":"b.json"},{"$ref":3}]}"#
    );
}

use super::*;
use crate::{Bound, Limits};

/// The keyword, place and bytes checking `value` against `schema` fails
/// at, or `None` where it meets it.
fn failed(schema: &str, value: &str) -> Option<(&'static str, String, Range<usize>)> {
    Schema::read(schema)
        .unwrap()
        .check(value)
        .unwrap()
        .map(|failure| (failure.keyword(), failure.at().to_owned(), failure.span()))
}

/// The keyword alone.
fn keyword(schema: &str, value: &str) -> Option<&'static str> {
    failed(schema, value).map(|(keyword, _, _)| keyword)
}

#[test]
fn a_failure_names_its_place_and_bytes_and_never_the_value() {
    let schema = Schema::read(r#"{"properties": {"token": {"maxLength": 3}}}"#).unwrap();
    let failure = schema
        .check(r#"{"token": "secret-value"}"#)
        .unwrap()
        .unwrap();
    assert_eq!(failure.keyword(), "maxLength");
    assert_eq!(failure.at(), "/properties/token/maxLength");
    assert_eq!(failure.document(), "");
    assert_eq!(failure.span(), 10..24);
    assert_eq!(
        failure.to_string(),
        r#"the value at bytes 10..24 does not meet `maxLength` at "/properties/token/maxLength" in """#
    );
    let logged = format!("{failure:?}");
    assert!(!logged.contains("secret"), "{logged}");
    assert!(logged.contains("maxLength"), "{logged}");
}

#[test]
fn a_false_schema_is_failed_at_its_own_place() {
    assert_eq!(
        failed(r#"{"properties": {"a": false}}"#, r#"{"a": 1}"#),
        Some(("false", "/properties/a".to_owned(), 6..7))
    );
    assert_eq!(failed("false", "1"), Some(("false", String::new(), 0..1)));
    assert_eq!(failed("true", "1"), None);
}

#[test]
fn the_keywords_are_applied_in_one_order() {
    assert_eq!(
        keyword(r#"{"minLength": 5, "type": "string"}"#, "1"),
        Some("type")
    );
    assert_eq!(
        keyword(r#"{"minimum": 5, "multipleOf": 2}"#, "3"),
        Some("multipleOf")
    );
    assert_eq!(keyword(r#"{"enum": [1], "const": 2}"#, "3"), Some("const"));
    assert_eq!(
        keyword(r#"{"allOf": [{"minimum": 9}], "maximum": 1}"#, "5"),
        Some("maximum")
    );
    assert_eq!(
        failed(
            r##"{"type": "number", "$ref": "#/$defs/s", "$defs": {"s": {"type": "string"}}}"##,
            "true"
        ),
        Some(("type", "/$defs/s/type".to_owned(), 0..4))
    );
}

#[test]
fn a_type_is_one_of_a_set_and_an_integer_any_whole_number() {
    for (value, expected) in [
        ("1", None),
        ("1.0", None),
        ("1e2", None),
        ("1.5", Some("type")),
    ] {
        assert_eq!(
            keyword(r#"{"type": "integer"}"#, value),
            expected,
            "{value}"
        );
    }
    assert_eq!(keyword(r#"{"type": ["string", "null"]}"#, "null"), None);
    assert_eq!(
        keyword(r#"{"type": ["string", "null"]}"#, "1"),
        Some("type")
    );
    assert_eq!(keyword(r#"{"type": "number"}"#, "1"), None);
    assert_eq!(keyword(r#"{"type": "boolean"}"#, "false"), None);
    assert_eq!(keyword(r#"{"type": "object"}"#, "[]"), Some("type"));
    assert_eq!(keyword(r#"{"type": "array"}"#, "{}"), Some("type"));
}

#[test]
fn numbers_are_compared_as_the_decimals_they_are_written_as() {
    assert_eq!(keyword(r#"{"multipleOf": 0.01}"#, "0.07"), None);
    assert_eq!(
        keyword(r#"{"multipleOf": 0.01}"#, "0.075"),
        Some("multipleOf")
    );
    assert_eq!(keyword(r#"{"multipleOf": 0.1}"#, "1e400"), None);
    assert_eq!(keyword(r#"{"maximum": 1e400}"#, "1e399"), None);
    assert_eq!(
        keyword(r#"{"exclusiveMaximum": 1}"#, "1.0"),
        Some("exclusiveMaximum")
    );
    assert_eq!(
        keyword(r#"{"exclusiveMinimum": 1}"#, "1.0"),
        Some("exclusiveMinimum")
    );
    assert_eq!(keyword(r#"{"minimum": -1}"#, "-1.5"), Some("minimum"));
    assert_eq!(keyword(r#"{"const": 1}"#, "1.00"), None);
    assert_eq!(keyword(r#"{"enum": [0]}"#, "-0"), None);
}

#[test]
fn a_length_is_counted_in_characters() {
    assert_eq!(keyword(r#"{"maxLength": 1}"#, "\"\u{1F600}\""), None);
    assert_eq!(keyword(r#"{"maxLength": 1}"#, r#""😀""#), None);
    assert_eq!(
        keyword(r#"{"minLength": 2}"#, "\"\u{e9}\""),
        Some("minLength")
    );
}

#[test]
fn a_pattern_is_found_anywhere_in_the_string() {
    assert_eq!(keyword(r#"{"pattern": "b"}"#, r#""abc""#), None);
    assert_eq!(keyword(r#"{"pattern": "^b"}"#, r#""abc""#), Some("pattern"));
    assert_eq!(keyword(r#"{"pattern": "^b"}"#, "1"), None);
}

#[test]
fn items_are_checked_in_place_then_by_the_rest() {
    let schema = r#"{"prefixItems": [{"type": "string"}], "items": {"type": "integer"}}"#;
    assert_eq!(keyword(schema, r#"["a", 1, 2]"#), None);
    assert_eq!(
        failed(schema, "[1, 1]"),
        Some(("type", "/prefixItems/0/type".to_owned(), 1..2))
    );
    assert_eq!(
        failed(schema, r#"["a", 1, "b"]"#),
        Some(("type", "/items/type".to_owned(), 9..12))
    );
    assert_eq!(keyword(r#"{"maxItems": 1}"#, "[1, 2]"), Some("maxItems"));
    assert_eq!(keyword(r#"{"minItems": 1}"#, "[]"), Some("minItems"));
}

#[test]
fn unique_items_compare_as_json_does() {
    let unique = r#"{"uniqueItems": true}"#;
    assert_eq!(keyword(unique, "[1, 1.0]"), Some("uniqueItems"));
    assert_eq!(
        keyword(unique, r#"[{"a": 1, "b": 2}, {"b": 2, "a": 1}]"#),
        Some("uniqueItems")
    );
    assert_eq!(keyword(unique, "[[1], [true]]"), None);
    assert_eq!(keyword(unique, r#"[0, false, "", null, [], {}]"#), None);
    assert_eq!(keyword(r#"{"uniqueItems": false}"#, "[1, 1]"), None);
}

#[test]
fn contains_counts_the_items_that_meet_it() {
    let strings = r#"{"contains": {"type": "string"}"#;
    assert_eq!(keyword(&format!("{strings}}}"), "[1]"), Some("contains"));
    assert_eq!(keyword(&format!("{strings}}}"), r#"[1, "a"]"#), None);
    assert_eq!(
        keyword(&format!(r#"{strings}, "minContains": 2}}"#), r#"["a", 1]"#),
        Some("minContains")
    );
    assert_eq!(
        keyword(
            &format!(r#"{strings}, "maxContains": 1}}"#),
            r#"["a", "b"]"#
        ),
        Some("maxContains")
    );
    assert_eq!(
        keyword(&format!(r#"{strings}, "minContains": 0}}"#), "[]"),
        None
    );
    assert_eq!(keyword(&format!("{strings}}}"), "{}"), None);
}

#[test]
fn an_object_is_checked_by_count_name_and_member() {
    assert_eq!(
        keyword(r#"{"maxProperties": 1}"#, r#"{"a": 1, "b": 2}"#),
        Some("maxProperties")
    );
    assert_eq!(
        keyword(r#"{"minProperties": 1}"#, "{}"),
        Some("minProperties")
    );
    assert_eq!(
        failed(r#"{"required": ["a"]}"#, r#"{"b": 1}"#),
        Some(("required", "/required".to_owned(), 0..8))
    );
    assert_eq!(
        failed(r#"{"dependentRequired": {"a": ["b"]}}"#, r#"{"a": 1}"#),
        Some(("dependentRequired", "/dependentRequired".to_owned(), 0..8))
    );
    assert_eq!(
        keyword(r#"{"dependentRequired": {"a": ["b"]}}"#, r#"{"b": 1}"#),
        None
    );
    assert_eq!(
        failed(r#"{"propertyNames": {"maxLength": 2}}"#, r#"{"abc": 1}"#),
        Some(("maxLength", "/propertyNames/maxLength".to_owned(), 1..6))
    );
    assert_eq!(
        failed(
            r#"{"dependentSchemas": {"a": {"required": ["b"]}}}"#,
            r#"{"a": 1}"#
        ),
        Some(("required", "/dependentSchemas/a/required".to_owned(), 0..8))
    );
}

#[test]
fn additional_properties_are_those_no_property_or_pattern_names() {
    let schema = r#"{"properties": {"a": {}}, "patternProperties": {"^x": {"type": "integer"}}, "additionalProperties": false}"#;
    assert_eq!(keyword(schema, r#"{"a": "s", "x1": 2}"#), None);
    assert_eq!(
        failed(schema, r#"{"a": 1, "x1": "s"}"#),
        Some(("type", "/patternProperties/^x/type".to_owned(), 15..18))
    );
    assert_eq!(
        failed(schema, r#"{"a": 1, "y": 2}"#),
        Some(("false", "/additionalProperties".to_owned(), 14..15))
    );
}

#[test]
fn the_later_of_two_members_of_one_key_is_the_one_checked() {
    let schema = r#"{"properties": {"a": {"type": "string"}}, "maxProperties": 1}"#;
    assert_eq!(keyword(schema, r#"{"a": 1, "a": "x"}"#), None);
    assert_eq!(keyword(schema, r#"{"a": "x", "a": 1}"#), Some("type"));
}

#[test]
fn a_keyword_that_counts_its_schemas_answers_as_itself() {
    assert_eq!(
        failed(r#"{"anyOf": [{"type": "string"}, {"type": "null"}]}"#, "1"),
        Some(("anyOf", "/anyOf".to_owned(), 0..1))
    );
    assert_eq!(
        keyword(r#"{"oneOf": [{"minimum": 0}, {"maximum": 10}]}"#, "5"),
        Some("oneOf")
    );
    assert_eq!(
        keyword(r#"{"oneOf": [{"minimum": 0}, {"maximum": 10}]}"#, "11"),
        None
    );
    assert_eq!(
        keyword(r#"{"oneOf": [{"minimum": 20}, {"maximum": 10}]}"#, "15"),
        Some("oneOf")
    );
    assert_eq!(keyword(r#"{"not": {}}"#, "1"), Some("not"));
    assert_eq!(keyword(r#"{"not": false}"#, "1"), None);
    assert_eq!(
        failed(r#"{"allOf": [{}, {"type": "string"}]}"#, "1"),
        Some(("type", "/allOf/1/type".to_owned(), 0..1))
    );
}

#[test]
fn a_condition_chooses_the_schema_applied() {
    let schema =
        r#"{"if": {"type": "string"}, "then": {"minLength": 2}, "else": {"type": "null"}}"#;
    assert_eq!(
        failed(schema, r#""a""#),
        Some(("minLength", "/then/minLength".to_owned(), 0..3))
    );
    assert_eq!(
        failed(schema, "1"),
        Some(("type", "/else/type".to_owned(), 0..1))
    );
    assert_eq!(keyword(schema, "null"), None);
    assert_eq!(keyword(schema, r#""ab""#), None);
    assert_eq!(keyword(r#"{"then": false, "else": false}"#, "1"), None);
}

#[test]
fn a_check_is_held_to_the_work_and_nesting_the_limits_take() {
    let read = |limits: Limits| Schema::read_all("", &[("", r#"{"items": {}}"#)], &limits).unwrap();
    let error = read(Limits::new().work(2)).check("[1, 2]").unwrap_err();
    assert_eq!(error.kind(), "too_much");
    assert_eq!(
        (error.document(), error.at(), error.keyword()),
        (None, "", None)
    );
    assert!(
        read(Limits::new().work(3))
            .check("[1, 2]")
            .unwrap()
            .is_none()
    );
    let error = read(Limits::new().nesting(1)).check("[1]").unwrap_err();
    assert_eq!(error.kind(), "too_deep");
    assert!(
        read(Limits::new().nesting(2))
            .check("[1]")
            .unwrap()
            .is_none()
    );
    // One for the schema, and the pattern's two instructions for each
    // character and one.
    let pattern =
        Schema::read_all("", &[("", r#"{"pattern": "a"}"#)], &Limits::new().work(5)).unwrap();
    assert!(pattern.check(r#""a""#).unwrap().is_none());
    assert_eq!(pattern.check(r#""aaaa""#).unwrap_err().kind(), "too_much");
    // One for the schema, and one for a string looked up among the strings
    // of an `enum`, however many it lists; a value of another kind is
    // compared with each value in turn.
    let listed = Schema::read_all(
        "",
        &[("", r#"{"enum": [1, null, "a", "b", "c", "d"]}"#)],
        &Limits::new().work(2),
    )
    .unwrap();
    assert!(listed.check(r#""d""#).unwrap().is_none());
    assert_eq!(
        listed
            .check(r#""e""#)
            .unwrap()
            .map(|failure| failure.keyword()),
        Some("enum")
    );
    assert!(listed.check("1").unwrap().is_none());
    assert_eq!(listed.check("null").unwrap_err().kind(), "too_much");
    // One for the schema, and one for each member looked up, by a name of
    // the schema or, under `additionalProperties`, among its names.
    let looked = |schema: &str, work: u64| {
        Schema::read_all("", &[("", schema)], &Limits::new().work(work)).unwrap()
    };
    let required = r#"{"required": ["a", "b", "c"]}"#;
    let value = r#"{"a": 1, "b": 2, "c": 3}"#;
    assert_eq!(
        looked(required, 3).check(value).unwrap_err().kind(),
        "too_much"
    );
    assert!(looked(required, 4).check(value).unwrap().is_none());
    let named = r#"{"properties": {"a": {}}, "additionalProperties": false}"#;
    assert_eq!(
        looked(named, 3).check(r#"{"a": 1}"#).unwrap_err().kind(),
        "too_much"
    );
    assert!(looked(named, 4).check(r#"{"a": 1}"#).unwrap().is_none());
    // A class costs one for each of its ranges, for each character and one.
    let class = r#"{"pattern": "[ace]"}"#;
    assert_eq!(
        looked(class, 8).check(r#""a""#).unwrap_err().kind(),
        "too_much"
    );
    assert!(looked(class, 9).check(r#""a""#).unwrap().is_none());
}

/// What `value` held to `schema` answers with `work` to spend: the keyword
/// it is first off by, or the kind it is refused by.
fn within(schema: &str, value: &str, work: u64) -> Result<Option<&'static str>, &'static str> {
    Schema::read_all("", &[("", schema)], &Limits::new().work(work))
        .unwrap()
        .check(value)
        .map(|failure| failure.map(|failure| failure.keyword()))
        .map_err(|error| error.kind())
}

#[test]
fn a_number_held_to_a_keyword_spends_its_significant_digits() {
    // One for the schema, and ten for the digits `multipleOf` divides.
    let multiple = r#"{"multipleOf": 1}"#;
    assert_eq!(within(multiple, "1234567891", 10), Err("too_much"));
    assert_eq!(within(multiple, "1234567891", 11), Ok(None));
    assert_eq!(
        within(r#"{"multipleOf": 2}"#, "1234567891", 11),
        Ok(Some("multipleOf"))
    );
    // Zeros after the last digit are no digits, and zero costs one.
    assert_eq!(within(multiple, "1000000000", 2), Ok(None));
    assert_eq!(within(multiple, "0", 2), Ok(None));
    assert_eq!(within(multiple, "0", 1), Err("too_much"));
    // Each bound asked spends them again, in the order a check asks.
    let bounded = r#"{"minimum": 0, "maximum": 99999}"#;
    assert_eq!(within(bounded, "12345", 10), Err("too_much"));
    assert_eq!(within(bounded, "12345", 11), Ok(None));
    assert_eq!(within(bounded, "123456", 7), Ok(Some("maximum")));
    assert_eq!(within(bounded, "123456", 6), Err("too_much"));
    let exclusive = r#"{"exclusiveMinimum": 0, "exclusiveMaximum": 100}"#;
    assert_eq!(within(exclusive, "12", 4), Err("too_much"));
    assert_eq!(within(exclusive, "12", 5), Ok(None));
    assert_eq!(within(exclusive, "-12", 5), Ok(Some("exclusiveMinimum")));
    assert_eq!(within(exclusive, "120", 3), Ok(Some("exclusiveMaximum")));
    assert_eq!(within(exclusive, "120", 2), Err("too_much"));
    // A number held to no keyword of a number spends nothing for it.
    assert_eq!(within(r#"{"type": "number"}"#, "1234567891", 1), Ok(None));
}

#[test]
fn a_string_compared_or_looked_up_spends_its_characters() {
    // `const`: the characters of the shorter of the two strings.
    let constant = r#"{"const": "abcdefghij"}"#;
    assert_eq!(within(constant, r#""abcdefghij""#, 10), Err("too_much"));
    assert_eq!(within(constant, r#""abcdefghij""#, 11), Ok(None));
    assert_eq!(within(constant, r#""abc""#, 4), Ok(Some("const")));
    assert_eq!(within(constant, r#""abc""#, 3), Err("too_much"));
    assert_eq!(
        within(constant, "12", 2),
        Ok(Some("const")),
        "two kinds are one"
    );
    // `enum`: the characters of the string looked up among its strings.
    let listed = r#"{"enum": ["abcdefghij", 1]}"#;
    assert_eq!(within(listed, r#""abcdefghij""#, 10), Err("too_much"));
    assert_eq!(within(listed, r#""abcdefghij""#, 11), Ok(None));
    assert_eq!(within(listed, r#""""#, 2), Ok(Some("enum")), "at least one");
    // A name of the schema looked up in the value: its characters.
    let required = r#"{"required": ["abcdefghij"]}"#;
    assert_eq!(
        within(required, r#"{"abcdefghij": 1}"#, 10),
        Err("too_much")
    );
    assert_eq!(within(required, r#"{"abcdefghij": 1}"#, 11), Ok(None));
    assert_eq!(within(required, "{}", 11), Ok(Some("required")));
    let empty = r#"{"required": [""]}"#;
    assert_eq!(within(empty, r#"{"": 1}"#, 1), Err("too_much"));
    assert_eq!(within(empty, r#"{"": 1}"#, 2), Ok(None));
    // A key of the value looked up among the schema's names: its characters.
    let rest = r#"{"additionalProperties": {}}"#;
    assert_eq!(within(rest, r#"{"abcde": 1}"#, 6), Err("too_much"));
    assert_eq!(within(rest, r#"{"abcde": 1}"#, 7), Ok(None));
    // Two objects: the pair, then each key and each pair of members.
    let unique = r#"{"uniqueItems": true}"#;
    let twice = r#"[{"abc": "xy"}, {"abc": "xy"}]"#;
    assert_eq!(within(unique, twice, 6), Err("too_much"));
    assert_eq!(within(unique, twice, 7), Ok(Some("uniqueItems")));
}

#[test]
fn a_length_is_counted_once_as_the_value_is_read() {
    // Neither a string's length nor a key held as a string is spent: each
    // was counted as the value was read.
    let long = format!("\"{}\"", "\u{1f409}".repeat(1000));
    assert_eq!(
        within(r#"{"maxLength": 999}"#, &long, 1),
        Ok(Some("maxLength"))
    );
    assert_eq!(within(r#"{"minLength": 1000}"#, &long, 1), Ok(None));
    let named = format!("{{{long}: 1}}");
    let names = r#"{"propertyNames": {"maxLength": 999}}"#;
    assert_eq!(within(names, &named, 2), Ok(Some("maxLength")));
    assert_eq!(within(names, &named, 1), Err("too_much"));
}

#[test]
fn a_value_that_is_not_json_is_named_by_its_line_and_byte() {
    let error = Schema::read("{}").unwrap().check("[1,").unwrap_err();
    assert_eq!(error.kind(), "end");
    assert_eq!(error.document(), None);
    assert_eq!((error.line(), error.offset()), (Some(1), Some(3)));
    let deep = Schema::read_all("", &[("", "{}")], &Limits::new().depth(1)).unwrap();
    let error = deep.check("[[]]").unwrap_err();
    assert_eq!(
        (error.reason(), error.offset()),
        (
            Kind::TooDeep {
                what: Bound::Depth,
                limit: 1
            },
            Some(1)
        )
    );
}

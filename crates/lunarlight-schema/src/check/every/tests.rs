// What a test expects, as [`places`] answers it.
use lunarlight_testkit::named as these;

use super::*;
use crate::Limits;

/// Every place `value` is off `schema`, at most sixteen: each its pointer
/// and the keyword it does not meet.
fn places(schema: &str, value: &str) -> Vec<(String, &'static str)> {
    let schema = Schema::read(schema).unwrap();
    named(&schema.check_every(value, 16).unwrap())
}

/// The pointer and the keyword of each place of `every`.
fn named(every: &Every) -> Vec<(String, &'static str)> {
    let places = every.places().iter();
    places
        .map(|unmet| (unmet.pointer().to_owned(), unmet.failure().keyword()))
        .collect()
}

/// A person, whose name and email have to be there.
const PERSON: &str = r#"{
    "type": "object",
    "required": ["name", "email"],
    "properties": {"age": {"minimum": 0}, "name": {"type": "string"}}
}"#;

#[test]
fn a_value_that_meets_its_schema_is_off_at_no_place() {
    let schema = Schema::read(PERSON).unwrap();
    let every = schema
        .check_every(r#"{"name": "Ada", "email": "a@b.example", "age": 36}"#, 16)
        .unwrap();
    assert_eq!(every.places().len(), 0);
    assert!(!every.is_cut());
    assert!(every.holds());
    assert_eq!(places("true", "1"), these(&[]));
    assert_eq!(places(r#"{"type": "null"}"#, "null"), these(&[]));
}

#[test]
fn each_place_is_named_by_its_pointer_with_its_keyword_its_place_and_its_bytes() {
    let schema = Schema::read(PERSON).unwrap();
    let every = schema.check_every(r#"{"age": -1}"#, 16).unwrap();
    assert_eq!(
        named(&every),
        these(&[
            ("/name", "required"),
            ("/email", "required"),
            ("/age", "minimum")
        ])
    );
    assert!(!every.is_cut());
    assert!(!every.holds());
    let [name, _, age] = every.places() else {
        panic!("three places are off");
    };
    assert_eq!(name.failure().at(), "/required");
    assert_eq!(name.failure().span(), 0..11, "the object that lacks it");
    assert_eq!(age.failure().at(), "/properties/age/minimum");
    assert_eq!(age.failure().span(), 8..10);
}

#[test]
fn a_place_shows_its_failure_and_never_the_keys_of_the_value() {
    let schema = Schema::read(r#"{"additionalProperties": false}"#).unwrap();
    let every = schema.check_every(r#"{"hunter2": 1}"#, 16).unwrap();
    let [unmet] = every.places() else {
        panic!("one place is off");
    };
    assert_eq!(unmet.pointer(), "/hunter2");
    assert_eq!(
        unmet.to_string(),
        r#"the value at bytes 12..13 does not meet `false` at "/additionalProperties" in """#
    );
    assert_eq!(unmet.to_string(), unmet.failure().to_string());
    assert_eq!(
        format!("{unmet:?}"),
        format!(
            "Unmet {{ pointer_bytes: 8, failure: {:?} }}",
            unmet.failure()
        )
    );
    assert!(!format!("{every:?}").contains("hunter2"));
}

/// How many places `value` is off `schema`, checked with `work` to spend,
/// or the kind it is refused by.
fn spent(schema: &str, value: &str, work: u64) -> Result<usize, &'static str> {
    let limits = Limits::new().work(work);
    let schema = Schema::read_all("", &[("", schema)], &limits).unwrap();
    schema
        .check_every(value, 16)
        .map(|every| every.places().len())
        .map_err(|error| error.kind())
}

#[test]
fn a_member_looked_up_spends_its_key() {
    // The schema itself is one, and each name it looks up its characters,
    // at least one.
    let required = r#"{"required": ["a"]}"#;
    assert_eq!(spent(required, r#"{"a": 1}"#, 1), Err("too_much"));
    assert_eq!(spent(required, r#"{"a": 1}"#, 2), Ok(0));
    let named = r#"{"properties": {"a": false}}"#;
    assert_eq!(spent(named, "{}", 1), Err("too_much"));
    assert_eq!(spent(named, "{}", 2), Ok(0));
    let needs = r#"{"dependentRequired": {"a": ["b"]}}"#;
    assert_eq!(spent(needs, r#"{"a": 1, "b": 2}"#, 2), Err("too_much"));
    assert_eq!(spent(needs, r#"{"a": 1, "b": 2}"#, 3), Ok(0));
    let long = r#"{"required": ["abcdefghij"]}"#;
    assert_eq!(spent(long, "{}", 10), Err("too_much"));
    assert_eq!(spent(long, "{}", 11), Err("too_much"), "and `/abcdefghij`");
    assert_eq!(spent(long, "{}", 22), Ok(1));
    // A key of the value, among the schema's names, and the schema of
    // what is left: five, one, and `/abcde` where it is off.
    let rest = r#"{"additionalProperties": false}"#;
    assert_eq!(spent(rest, r#"{"abcde": 1}"#, 12), Err("too_much"));
    assert_eq!(spent(rest, r#"{"abcde": 1}"#, 13), Ok(1));
    // A number, its digits for each keyword it is held to.
    let number = r#"{"multipleOf": 1, "maximum": 1e10}"#;
    assert_eq!(spent(number, "1234567891", 20), Err("too_much"));
    assert_eq!(spent(number, "1234567891", 21), Ok(0));
    let schemas = r#"{"dependentSchemas": {"a": false}}"#;
    assert_eq!(spent(schemas, "{}", 1), Err("too_much"));
    assert_eq!(spent(schemas, "{}", 2), Ok(0));
}

#[test]
fn a_pointer_written_is_work_spent_by_its_bytes() {
    let items = r#"{"items": {"type": "string"}}"#;
    assert_eq!(spent(items, "[1]", 3), Err("too_much"));
    assert_eq!(spent(items, "[1]", 4), Ok(1), "two schemas and `/0`");
    assert_eq!(spent(items, "[1]", 5), Ok(1));
    assert_eq!(spent(items, r#"["a"]"#, 2), Ok(0), "no place, no pointer");
    let closed = r#"{"additionalProperties": false}"#;
    assert_eq!(spent(closed, r#"{"é": 1}"#, 5), Err("too_much"));
    assert_eq!(
        spent(closed, r#"{"é": 1}"#, 6),
        Ok(1),
        "`/é` is three bytes"
    );
    assert_eq!(spent(closed, r#"{"a/b": 1}"#, 7), Err("too_much"));
    assert_eq!(
        spent(closed, r#"{"a/b": 1}"#, 8),
        Ok(1),
        "`/a~1b` as written"
    );
    let twice = r#"{"items": {"type": "string", "allOf": [{"type": "boolean"}]}}"#;
    assert_eq!(spent(twice, "[1]", 6), Err("too_much"));
    assert_eq!(
        spent(twice, "[1]", 7),
        Ok(1),
        "a place found twice is written twice"
    );
}

#[test]
fn the_value_itself_is_the_empty_pointer() {
    assert_eq!(places(r#"{"type": "string"}"#, "1"), these(&[("", "type")]));
    assert_eq!(places("false", "1"), these(&[("", "false")]));
}

#[test]
fn the_check_stops_at_the_first_place_past_the_count_asked_for() {
    let schema = Schema::read(PERSON).unwrap();
    let asked = |most| {
        let every = schema.check_every(r#"{"age": -1}"#, most).unwrap();
        (every.places().len(), every.is_cut(), every.holds())
    };
    assert_eq!(asked(4), (3, false, false));
    assert_eq!(asked(3), (3, false, false), "as many as are off");
    assert_eq!(asked(2), (2, true, false));
    assert_eq!(asked(0), (0, true, false), "off, and no place named");
    let nested = Schema::read(r#"{"items": {"items": {"type": "string"}}}"#).unwrap();
    let every = nested.check_every("[[1, 2], [3]]", 1).unwrap();
    assert_eq!(named(&every), these(&[("/0/0", "type")]));
    assert!(
        every.is_cut(),
        "a place past the count stops the walk it is deep in"
    );
}

#[test]
fn a_place_has_one_reason_the_first_found_and_counts_once() {
    let schema =
        Schema::read(r#"{"minLength": 5, "allOf": [{"pattern": "^a"}, {"maxLength": 0}]}"#);
    let every = schema.unwrap().check_every(r#""b""#, 1).unwrap();
    assert_eq!(named(&every), these(&[("", "minLength")]));
    assert!(
        !every.is_cut(),
        "a second reason for one place is no second place"
    );
}

#[test]
fn a_value_s_own_keywords_are_asked_in_one_order() {
    for (schema, value, keyword) in [
        (r#"{"enum": [2], "minimum": 5}"#, "1", "enum"),
        (r#"{"const": 1}"#, "null", "const"),
        (r#"{"minimum": 5, "not": {}}"#, "1", "minimum"),
        (r#"{"maxLength": 1, "not": {}}"#, r#""ab""#, "maxLength"),
        (r#"{"maxItems": 0, "contains": false}"#, "[1]", "maxItems"),
        (
            r#"{"contains": {"type": "string"}, "not": {}}"#,
            "[1]",
            "contains",
        ),
        (
            r#"{"maxProperties": 0, "not": {}}"#,
            r#"{"a": 1}"#,
            "maxProperties",
        ),
        (r#"{"not": {}}"#, "true", "not"),
        (r#"{"anyOf": [false]}"#, "1", "anyOf"),
        (r#"{"oneOf": [true, true]}"#, "1", "oneOf"),
    ] {
        assert_eq!(places(schema, value), these(&[("", keyword)]), "{schema}");
    }
}

#[test]
fn a_format_that_asserts_is_the_last_of_a_value_s_own_keywords() {
    let asserting = |schema: &str| Schema::read(schema).unwrap().asserting_formats();
    let alone = asserting(r#"{"format": "ipv4"}"#);
    let every = alone.check_every(r#""no address""#, 16).unwrap();
    assert_eq!(named(&every), these(&[("", "format")]));
    let after = asserting(r#"{"format": "ipv4", "not": {}}"#);
    let every = after.check_every(r#""no address""#, 16).unwrap();
    assert_eq!(named(&every), these(&[("", "not")]));
    assert_eq!(
        places(r#"{"format": "ipv4"}"#, r#""no address""#),
        these(&[])
    );
}

#[test]
fn a_value_off_by_its_own_keyword_is_walked_into_all_the_same() {
    assert_eq!(
        places(r#"{"minItems": 3, "items": {"type": "string"}}"#, "[1]"),
        these(&[("", "minItems"), ("/0", "type")])
    );
    assert_eq!(
        places(
            r#"{"minProperties": 2, "properties": {"a": {"type": "string"}}}"#,
            r#"{"a": 1}"#
        ),
        these(&[("", "minProperties"), ("/a", "type")])
    );
}

#[test]
fn each_item_is_held_to_the_schema_of_its_place() {
    let both = r#"{"prefixItems": [{"type": "string"}, {"type": "number"}], "items": {"type": "boolean"}}"#;
    assert_eq!(
        places(both, r#"["a", "b", 1, true]"#),
        these(&[("/1", "type"), ("/2", "type")])
    );
    assert_eq!(
        places(r#"{"prefixItems": [{"type": "string"}]}"#, "[1, 2]"),
        these(&[("/0", "type")]),
        "an item past the prefix with no `items` is held to nothing"
    );
    assert_eq!(
        places(r#"{"items": {"type": "string"}}"#, r#"[1, "a", 2]"#),
        these(&[("/0", "type"), ("/2", "type")])
    );
}

#[test]
fn a_pointer_names_each_step_into_the_value_and_escapes_it() {
    let nested =
        r#"{"properties": {"list": {"items": {"properties": {"n": {"type": "number"}}}}}}"#;
    assert_eq!(
        places(nested, r#"{"list": [{"n": 1}, {"n": "x"}]}"#),
        these(&[("/list/1/n", "type")])
    );
    assert_eq!(
        places(r#"{"additionalProperties": false}"#, r#"{"a/b~c": 1}"#),
        these(&[("/a~1b~0c", "false")])
    );
}

#[test]
fn a_member_is_held_to_what_names_it_a_pattern_that_finds_it_or_the_rest() {
    assert_eq!(
        places(
            r#"{"patternProperties": {"^x": {"type": "number"}, "a$": {"minLength": 2}}}"#,
            r#"{"xa": "s", "y": "s", "xb": 1, "ya": "s"}"#
        ),
        these(&[("/xa", "type"), ("/ya", "minLength")])
    );
    let closed = r#"{
        "properties": {"a": {}},
        "patternProperties": {"^x": {}},
        "additionalProperties": false
    }"#;
    assert_eq!(
        places(closed, r#"{"a": 1, "xa": 1, "b": 1, "c": 2}"#),
        these(&[("/b", "false"), ("/c", "false")])
    );
    assert_eq!(
        places(
            r#"{"properties": {"a": {"type": "string"}}}"#,
            r#"{"b": 1}"#
        ),
        these(&[]),
        "a member that is not there is held to nothing"
    );
}

#[test]
fn a_key_off_its_schema_is_its_member_s_place() {
    let schema = Schema::read(r#"{"propertyNames": {"maxLength": 1}}"#).unwrap();
    let every = schema.check_every(r#"{"ab": 1, "c": 2}"#, 16).unwrap();
    assert_eq!(named(&every), these(&[("/ab", "maxLength")]));
    let [key] = every.places() else {
        panic!("one key is off");
    };
    assert_eq!(key.failure().at(), "/propertyNames/maxLength");
    assert_eq!(key.failure().span(), 1..5, "the key");
}

#[test]
fn a_member_another_needs_is_a_place_of_its_own() {
    let needs = r#"{"dependentRequired": {"a": ["b", "c"]}}"#;
    assert_eq!(
        places(needs, r#"{"a": 1, "c": 1}"#),
        these(&[("/b", "dependentRequired")])
    );
    assert_eq!(places(needs, r#"{"c": 1}"#), these(&[]));
    let schemas = r#"{"dependentSchemas": {"a": {"required": ["b"]}}}"#;
    assert_eq!(places(schemas, r#"{"a": 1}"#), these(&[("/b", "required")]));
    assert_eq!(places(schemas, r#"{"c": 1}"#), these(&[]));
}

#[test]
fn a_reference_and_what_applies_in_place_are_walked_at_the_same_pointer() {
    let schema = Schema::read(
        r##"{"$ref": "#/$defs/a", "$defs": {"a": {"properties": {"x": {"type": "string"}}}}}"##,
    )
    .unwrap();
    let every = schema.check_every(r#"{"x": 1}"#, 16).unwrap();
    assert_eq!(named(&every), these(&[("/x", "type")]));
    assert_eq!(
        every.places()[0].failure().at(),
        "/$defs/a/properties/x/type"
    );
    assert_eq!(
        places(
            r#"{"allOf": [{"properties": {"a": {"type": "string"}}}, {"required": ["b"]}]}"#,
            r#"{"a": 1}"#
        ),
        these(&[("/a", "type"), ("/b", "required")])
    );
}

#[test]
fn a_value_is_walked_by_the_branch_its_condition_chooses() {
    let schema = r#"{
        "if": {"properties": {"kind": {"const": "a"}}},
        "then": {"required": ["x"]},
        "else": {"required": ["y"]}
    }"#;
    assert_eq!(
        places(schema, r#"{"kind": "a"}"#),
        these(&[("/x", "required")])
    );
    assert_eq!(
        places(schema, r#"{"kind": "b"}"#),
        these(&[("/y", "required")])
    );
    assert_eq!(
        places(r#"{"if": {"const": 1}, "then": false}"#, "2"),
        these(&[]),
        "a condition a value does not meet is no place it is off"
    );
}

#[test]
fn a_walk_agrees_with_a_check_on_whether_a_value_holds() {
    for (schema, value) in [
        (PERSON, r#"{"age": -1}"#),
        (PERSON, r#"{"name": "Ada", "email": "a"}"#),
        (r#"{"contains": {"type": "string"}}"#, "[1]"),
        (r#"{"contains": {"type": "string"}}"#, r#"["a"]"#),
        (r#"{"not": {"type": "string"}}"#, "1"),
        (r#"{"propertyNames": false}"#, "{}"),
    ] {
        let schema = Schema::read(schema).unwrap();
        let first = schema.check(value).unwrap();
        let every = schema.check_every(value, 16).unwrap();
        assert_eq!(first.is_none(), every.holds(), "{value}");
        assert_eq!(
            first.is_none(),
            schema.check_every(value, 0).unwrap().holds()
        );
    }
}

/// A schema of each item's own, read within `limits`.
fn read(limits: Limits) -> Schema {
    Schema::read_all("", &[("", r#"{"items": {}}"#)], &limits).unwrap()
}

#[test]
fn a_walk_is_held_to_the_limits_a_check_is() {
    let error = read(Limits::new().work(2)).check_every("[1, 2]", 16);
    assert_eq!(error.unwrap_err().kind(), "too_much");
    assert!(
        read(Limits::new().work(3))
            .check_every("[1, 2]", 16)
            .is_ok()
    );
    let error = read(Limits::new().nesting(1)).check_every("[1]", 16);
    assert_eq!(error.unwrap_err().kind(), "too_deep");
    assert!(
        read(Limits::new().nesting(2))
            .check_every("[1]", 16)
            .is_ok()
    );
    let error = Schema::read("{}")
        .unwrap()
        .check_every("[", 16)
        .unwrap_err();
    assert_eq!(error.kind(), "end");
    assert_eq!((error.line(), error.offset()), (Some(1), Some(1)));
}

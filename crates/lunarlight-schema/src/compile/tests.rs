use super::*;
use crate::testing::said;

fn refused(schema: &str) -> Error {
    Schema::read(schema).unwrap_err()
}

#[test]
fn each_type_is_a_bit_of_a_set() {
    let mut seen = 0_u8;
    for (name, bit) in TYPES {
        assert_eq!(bit.count_ones(), 1, "{name}");
        assert_eq!(seen & bit, 0, "{name}");
        seen |= bit;
    }
}

#[test]
fn a_keyword_that_holds_what_it_does_not_take_is_refused_at_its_place() {
    for (schema, keyword) in [
        (r#"{"type": "text"}"#, "type"),
        (r#"{"type": []}"#, "type"),
        (r#"{"type": ["string", 1]}"#, "type"),
        (r#"{"type": 1}"#, "type"),
        (r#"{"enum": {}}"#, "enum"),
        (r#"{"multipleOf": 0}"#, "multipleOf"),
        (r#"{"multipleOf": -2}"#, "multipleOf"),
        (r#"{"multipleOf": "2"}"#, "multipleOf"),
        (r#"{"maximum": "1"}"#, "maximum"),
        (r#"{"minLength": -1}"#, "minLength"),
        (r#"{"minLength": 1.5}"#, "minLength"),
        (r#"{"maxItems": true}"#, "maxItems"),
        (r#"{"pattern": 1}"#, "pattern"),
        (r#"{"uniqueItems": 1}"#, "uniqueItems"),
        (r#"{"required": ["a", 1]}"#, "required"),
        (r#"{"required": "a"}"#, "required"),
        (r#"{"dependentRequired": []}"#, "dependentRequired"),
        (r#"{"dependentRequired": {"a": "b"}}"#, "dependentRequired"),
        (r#"{"$ref": 1}"#, "$ref"),
    ] {
        let error = refused(schema);
        let at = format!("/{keyword}");
        assert_eq!(
            said(&error),
            ("invalid", Some(""), at.as_str(), Some(keyword)),
            "{schema}"
        );
    }
}

#[test]
fn a_whole_number_may_be_written_with_a_fraction_of_zero() {
    let schema = Schema::read(r#"{"minLength": 2.0, "maxItems": 1e1}"#).unwrap();
    assert_eq!(
        schema.check(r#""a""#).unwrap().map(|one| one.keyword()),
        Some("minLength")
    );
    assert!(schema.check("[1, 2, 3]").unwrap().is_none());
}

#[test]
fn a_divisor_of_more_digits_than_are_divided_exactly_is_too_large() {
    let error = refused(r#"{"multipleOf": 1.234567890123456789}"#);
    assert_eq!(
        said(&error),
        ("too_large", Some(""), "/multipleOf", Some("multipleOf"))
    );
    assert!(Schema::read(r#"{"multipleOf": 1.23456789012345678}"#).is_ok());
    assert!(Schema::read(r#"{"multipleOf": 1e-300}"#).is_ok());
}

#[test]
fn a_pattern_is_refused_where_it_is_not_taken_or_too_large() {
    let error = refused(r#"{"pattern": "(?=a)"}"#);
    assert_eq!(
        said(&error),
        ("pattern", Some(""), "/pattern", Some("pattern"))
    );
    let error = refused(r#"{"patternProperties": {"^a": {}, "(?<=a)": {}}}"#);
    assert_eq!(
        said(&error),
        (
            "pattern",
            Some(""),
            "/patternProperties/(?<=a)",
            Some("patternProperties")
        )
    );
    let limits = Limits::new().pattern(1);
    let error = Schema::read_all("", &[("", r#"{"pattern": "abcd"}"#)], &limits).unwrap_err();
    assert_eq!(
        said(&error),
        ("too_large", Some(""), "/pattern", Some("pattern"))
    );
}

#[test]
fn a_schema_that_reaches_itself_in_place_is_a_cycle() {
    for (schema, at) in [
        (r##"{"$ref": "#"}"##, ""),
        (r##"{"allOf": [{"$ref": "#"}]}"##, ""),
        (
            r##"{"$defs": {"a": {"$ref": "#/$defs/b"}, "b": {"anyOf": [{"$ref": "#/$defs/a"}]}}}"##,
            "/$defs/a",
        ),
        (
            r##"{"$defs": {"a": {"not": {"$ref": "#/$defs/a"}}}}"##,
            "/$defs/a",
        ),
        (r##"{"if": {"$ref": "#"}}"##, ""),
        (r##"{"dependentSchemas": {"a": {"$ref": "#"}}}"##, ""),
    ] {
        let error = refused(schema);
        assert_eq!(said(&error), ("cycle", Some(""), at, None), "{schema}");
    }
}

#[test]
fn a_schema_that_reaches_itself_through_the_value_is_no_cycle() {
    let schema = Schema::read(
        r##"{"properties": {"next": {"$ref": "#"}}, "items": {"$ref": "#"}, "type": ["object", "array", "null"]}"##,
    )
    .unwrap();
    assert!(
        schema
            .check(r#"{"next": {"next": [null, {}]}}"#)
            .unwrap()
            .is_none()
    );
    let failure = schema.check(r#"{"next": [1]}"#).unwrap().unwrap();
    assert_eq!(failure.at(), "/type");
    assert_eq!(failure.span(), 10..11);
}

#[test]
fn the_entry_is_one_of_the_documents() {
    let error = Schema::read_all("missing.json", &[("a.json", "{}")], &Limits::new()).unwrap_err();
    assert_eq!(said(&error), ("remote", Some("missing.json"), "", None));
}

#[test]
fn more_documents_than_the_limits_take_are_refused_at_the_first_past_them() {
    let limits = Limits::new().documents(1);
    let error = Schema::read_all("a", &[("a", "{}"), ("b", "{}")], &limits).unwrap_err();
    assert_eq!(said(&error), ("too_large", Some("b"), "", None));
}

#[test]
fn a_document_that_is_not_json_is_named_with_its_line_and_byte() {
    let error = Schema::read_all("a", &[("a", "{}"), ("b", "{\n,")], &Limits::new()).unwrap_err();
    assert_eq!(error.kind(), "unexpected");
    assert_eq!(error.document(), Some("b"));
    assert_eq!((error.line(), error.offset()), (Some(2), Some(2)));
    let deep = Limits::new().depth(1);
    let error = Schema::read_all("a", &[("a", r#"{"items": {}}"#)], &deep).unwrap_err();
    assert_eq!(
        (error.reason(), error.offset()),
        (
            Kind::TooDeep {
                what: Bound::Depth,
                limit: 1
            },
            Some(10)
        )
    );
    let long = Limits::new().bytes(1);
    let error = Schema::read_all("a", &[("a", "{}")], &long).unwrap_err();
    assert_eq!(
        error.reason(),
        Kind::TooLarge {
            what: Bound::Bytes,
            limit: 1
        }
    );
}

#[test]
fn a_schema_is_logged_by_its_size_alone() {
    let schema = Schema::read(r#"{"properties": {"secret": {"const": "hunter2"}}}"#).unwrap();
    let logged = format!("{schema:?}");
    assert_eq!(logged, "Schema { documents: 1, schemas: 2, .. }");
    assert_eq!(schema.limits(), Limits::new());
}

#[test]
fn annotations_are_kept_for_the_model_and_assert_nothing() {
    let schema = Schema::read(
        r#"{"title": "T", "description": "D", "format": "email", "contentMediaType": "text/html", "contentSchema": false, "deprecated": true}"#,
    )
    .unwrap();
    assert!(schema.check(r#""not an email""#).unwrap().is_none());
    let keywords = schema.keywords(0).unwrap();
    assert_eq!(keywords.title.as_deref(), Some("T"));
    assert_eq!(keywords.description.as_deref(), Some("D"));
    assert_eq!(keywords.format.as_deref(), Some("email"));
    assert_eq!(
        keywords.present,
        [
            "title",
            "description",
            "format",
            "contentMediaType",
            "contentSchema",
            "deprecated"
        ]
    );
    assert!(schema.keywords(1).is_none());
    assert!(schema.keywords(2).is_none());
}

#[test]
fn a_format_asserts_only_where_the_schema_is_made_to_assert_it() {
    let schema = Schema::read(r#"{"format": "date-time"}"#).unwrap();
    assert!(!schema.asserts_formats());
    assert_eq!(schema.check(r#""yesterday""#).unwrap(), None);
    let asserting = schema.asserting_formats();
    assert!(asserting.asserts_formats());
    let failure = asserting.check(r#""yesterday""#).unwrap();
    assert_eq!(
        failure.map(|failure| failure.keyword().to_owned()),
        Some("format".to_owned())
    );
}

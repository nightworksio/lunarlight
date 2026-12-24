use super::*;

/// The format `schema` is refused for as the type `Formed`'s: where it is,
/// its name, and the one it most likely meant.
fn refused(schema: &str) -> Option<(String, String, Option<&'static str>)> {
    unknown("Formed", schema).map(|unknown| {
        assert_eq!(unknown.of(), "Formed");
        (
            unknown.pointer().to_owned(),
            unknown.name().to_owned(),
            unknown.meant(),
        )
    })
}

/// The schema of a value of `kind`, written as JSON writes it, that names
/// `format`.
fn of(kind: &str, format: &str) -> String {
    format!(r#"{{"type": {kind}, "format": "{format}"}}"#)
}

/// Whether a schema of `kind` that names `format` is taken, or the name it
/// most likely meant where it is refused.
fn meant(kind: &str, format: &str) -> Result<(), Option<&'static str>> {
    match refused(&of(kind, format)) {
        Some((pointer, name, meant)) => {
            assert_eq!((pointer.as_str(), name.as_str()), ("/format", format));
            Err(meant)
        }
        None => Ok(()),
    }
}

/// The width each whole number is said to have.
fn widths() -> Vec<&'static str> {
    WIDTHS.iter().map(|(format, _)| *format).collect()
}

#[test]
fn the_formats_known_are_the_two_lists_and_a_number_s_two() {
    assert_eq!(said_of("string"), FORMATS);
    assert_eq!(said_of("string").len(), 19);
    assert_eq!(
        said_of("integer"),
        [
            "int8", "int16", "int32", "int64", "int", "uint8", "uint16", "uint32", "uint64", "uint"
        ]
    );
    assert_eq!(said_of("number"), ["float", "double"]);
    for kind in ["object", "array", "boolean", "null", "", "String"] {
        assert!(said_of(kind).is_empty(), "{kind}");
    }
}

#[test]
fn every_format_known_for_its_type_is_taken() {
    for format in FORMATS {
        assert_eq!(meant(r#""string""#, format), Ok(()), "{format}");
    }
    for format in widths() {
        assert_eq!(meant(r#""integer""#, format), Ok(()), "{format}");
    }
    for format in FLOATS {
        assert_eq!(meant(r#""number""#, format), Ok(()), "{format}");
    }
}

#[test]
fn a_format_of_another_type_is_refused_and_no_name_is_guessed() {
    // `int` is two edits from `iri`, and is a whole number's all the same.
    for format in widths().into_iter().chain(FLOATS) {
        assert_eq!(meant(r#""string""#, format), Err(None), "{format}");
    }
    for format in FORMATS.into_iter().chain(FLOATS) {
        assert_eq!(meant(r#""integer""#, format), Err(None), "{format}");
    }
    for format in FORMATS.into_iter().chain(widths()) {
        assert_eq!(meant(r#""number""#, format), Err(None), "{format}");
    }
    for kind in [r#""object""#, r#""array""#, r#""boolean""#, r#""null""#] {
        assert_eq!(meant(kind, "email"), Err(None), "{kind}");
        assert_eq!(meant(kind, "emali"), Err(None), "{kind}");
    }
}

#[test]
fn a_schema_of_several_types_takes_the_formats_of_each() {
    assert_eq!(meant(r#"["integer", "null"]"#, "uint16"), Ok(()));
    assert_eq!(meant(r#"["string", "null"]"#, "email"), Ok(()));
    assert_eq!(meant(r#"["string", "integer"]"#, "int32"), Ok(()));
    assert_eq!(meant(r#"["string", "integer"]"#, "uuid"), Ok(()));
    assert_eq!(meant(r#"["string", "integer"]"#, "float"), Err(None));
    assert_eq!(meant(r#"["integer", "null"]"#, "email"), Err(None));
    assert_eq!(meant(r#"["null"]"#, "email"), Err(None));
    assert_eq!(meant("[]", "email"), Err(None));
    // What is no name of a type says nothing of one.
    assert_eq!(meant(r#"["integer", 3]"#, "int32"), Ok(()));
    assert_eq!(meant(r#"["integer", 3]"#, "email"), Err(None));
}

#[test]
fn a_schema_of_no_type_takes_the_formats_of_every_type() {
    for format in FORMATS.into_iter().chain(widths()).chain(FLOATS) {
        let schema = format!(r#"{{"format": "{format}"}}"#);
        assert_eq!(refused(&schema), None, "{format}");
    }
    let phone = ("/format".to_owned(), "phone".to_owned(), None);
    assert_eq!(refused(r#"{"format": "phone"}"#), Some(phone));
    let dat = ("/format".to_owned(), "dat".to_owned(), Some("date"));
    assert_eq!(refused(r#"{"format": "dat"}"#), Some(dat));
    // A type that is no name of one is the schema's own fault, read where
    // the schema is.
    assert_eq!(meant("3", "int32"), Ok(()));
    assert_eq!(meant("3", "phone"), Err(None));
}

#[test]
fn a_name_near_one_of_its_type_is_said_with_it() {
    for (kind, format, near) in [
        (r#""string""#, "emali", "email"),
        (r#""string""#, "Email", "email"),
        (r#""string""#, "date_time", "date-time"),
        (r#""string""#, "datetime", "date-time"),
        (r#""string""#, "url", "uri"),
        (r#""string""#, "idn-hostnxyz", "idn-hostname"),
        (r#""integer""#, "uint-32", "uint32"),
        (r#""integer""#, "Int64", "int64"),
        (r#""number""#, "folat", "float"),
    ] {
        assert_eq!(meant(kind, format), Err(Some(near)), "{format}");
    }
}

#[test]
fn a_name_near_none_is_said_alone() {
    // Three letters off in a short name are more than a slip, and two are
    // one however few letters it has.
    for format in ["phone", "telephone", "emxxx", "hostnxyz", ""] {
        assert_eq!(meant(r#""string""#, format), Err(None), "{format}");
    }
    assert_eq!(meant(r#""number""#, "decimal"), Err(None));
}

#[test]
fn a_format_is_found_in_each_schema_within_and_in_no_data() {
    for (schema, pointer) in [
        (
            r#"{"properties": {"a/b": {"format": "phone"}}}"#,
            "/properties/a~1b/format",
        ),
        (
            r#"{"items": {"type": "string", "format": "phone"}}"#,
            "/items/format",
        ),
        (
            r#"{"allOf": [true, {"format": "phone"}]}"#,
            "/allOf/1/format",
        ),
        (
            r#"{"$defs": {"A": {"not": {"format": "phone"}}}}"#,
            "/$defs/A/not/format",
        ),
        (
            r#"{"patternProperties": {"^a": {"format": "phone"}}}"#,
            "/patternProperties/^a/format",
        ),
    ] {
        let found = refused(schema).map(|(pointer, name, _)| (pointer, name));
        assert_eq!(
            found,
            Some((pointer.to_owned(), "phone".to_owned())),
            "{schema}"
        );
    }
    for schema in [
        r#"{"default": {"format": "phone"}}"#,
        r#"{"const": {"format": "phone"}}"#,
        r#"{"enum": [{"format": "phone"}]}"#,
        r#"{"examples": [{"format": "phone"}]}"#,
        r#"{"properties": {"format": {"type": "string"}}}"#,
        r#"{"properties": {"format": {"type": "string", "format": "email"}}}"#,
        r#"{"format": 3}"#,
        r#"{"format": ["phone"]}"#,
        r#"{"type": "string"}"#,
        "true",
        r#""phone""#,
    ] {
        assert_eq!(refused(schema), None, "{schema}");
    }
}

#[test]
fn the_first_of_several_in_the_text_is_the_one_said() {
    let schema =
        r#"{"properties": {"a": {"format": "one1"}, "b": {"format": "two2"}}, "format": "three3"}"#;
    let first = ("/properties/a/format".to_owned(), "one1".to_owned(), None);
    assert_eq!(refused(schema), Some(first));
    let schema = r#"{"format": "three3", "properties": {"a": {"format": "one1"}}}"#;
    let first = ("/format".to_owned(), "three3".to_owned(), None);
    assert_eq!(refused(schema), Some(first));
    // One that is known, before it or after it, is none of them.
    let schema = r#"{"properties": {"a": {"format": "date"}, "b": {"format": "two2"}, "c": {"format": "uuid"}}}"#;
    let first = ("/properties/b/format".to_owned(), "two2".to_owned(), None);
    assert_eq!(refused(schema), Some(first));
}

#[test]
fn a_text_that_is_no_json_names_no_format() {
    assert_eq!(refused(r#"{"format": "phone""#), None);
    assert_eq!(refused(""), None);
}

#[test]
fn an_unknown_format_says_where_it_is_and_what_was_meant() {
    let near = unknown("Contact", &of(r#""string""#, "emali")).unwrap();
    assert_eq!(
        near.to_string(),
        "`emali` at `/format` of `Contact`; did you mean `email`?"
    );
    let far = unknown("Contact", &of(r#""string""#, "phone")).unwrap();
    assert_eq!(
        far.to_string(),
        "`phone` at `/format` of `Contact`; a string's formats are `lunarlight_schema::FORMATS`, \
         a whole number's `lunarlight_codegen::WIDTHS`, and a number's `float` and `double`"
    );
    assert_eq!(
        (far.of(), far.pointer(), far.name(), far.meant()),
        ("Contact", "/format", "phone", None)
    );
    assert_eq!(near.meant(), Some("email"));
    assert_ne!(near, far);
    assert_eq!(near.clone(), near);
}

#[test]
fn only_a_type_held_to_the_known_formats_is_refused_for_another() {
    let schema = of(r#""string""#, "phone");
    let refused = Formats::Known.hold("Contact", &schema).unwrap_err();
    assert_eq!(Some(refused), unknown("Contact", &schema));
    assert_eq!(Formats::Any.hold("Contact", &schema), Ok(()));
    let known = of(r#""string""#, "email");
    assert_eq!(Formats::Known.hold("Contact", &known), Ok(()));
    assert_eq!(Formats::Any.hold("Contact", &known), Ok(()));
}

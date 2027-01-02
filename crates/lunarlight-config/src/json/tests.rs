use super::*;

fn got(text: &str, path: &[&str]) -> Option<String> {
    get(text, path, Limits::new()).unwrap()
}

fn put(text: &str, path: &[&str], value: &str) -> Result<String, &'static str> {
    set(text, path, value, Limits::new()).map_err(|error| error.kind())
}

#[test]
fn a_value_is_reached_through_objects_and_arrays_by_its_path() {
    let text =
        "{\"a\": {\"b\": [\"x\", -12, 1.5, 1e3, true, null, {\"c\": \"\\u00e9\"}]}, \"\": 0}";
    let at = |path: &str| got(text, &path.split('.').collect::<Vec<_>>());
    assert_eq!(at("a.b.0").as_deref(), Some("x"));
    assert_eq!(at("a.b.1").as_deref(), Some("-12"));
    assert_eq!(at("a.b.4").as_deref(), Some("true"));
    assert_eq!(at("a.b.6.c").as_deref(), Some("é"));
    // The empty key is a key.
    assert_eq!(at("").as_deref(), Some("0"));
    for nothing in [
        "a", "a.b", "a.b.2", "a.b.3", "a.b.5", "a.b.6", "a.b.7", "a.b.00", "a.b.x", "a.b.0.x", "c",
    ] {
        assert_eq!(at(nothing), None, "{nothing}");
    }
    // The document's own value is at the empty path.
    assert_eq!(got("\"x\"", &[]).as_deref(), Some("x"));
    // An object's key of digits is a key.
    assert_eq!(got("{\"0\": \"x\"}", &["0"]).as_deref(), Some("x"));
}

/// The file's bytes are held to the caller's limits alone, more than the JSON
/// reader takes unasked.
#[test]
fn a_file_as_long_as_the_limits_let_it_be_is_read() {
    let long = "x".repeat(1024 * 1024);
    let text = format!("{{\"a\": \"{long}\"}}");
    let limits = Limits::new().bytes(2 * 1024 * 1024);
    let read = get(&text, &["a"], limits).unwrap();
    assert!(read == Some(long), "the value is read whole");
}

#[test]
fn a_value_keeps_its_kind_where_the_new_text_is_of_it() {
    for (old, value, new) in [
        ("80", "8080", "8080"),
        ("80", "-1", "-1"),
        ("80", "0", "0"),
        ("80", "080", "\"080\""),
        ("80", "-", "\"-\""),
        ("80", "", "\"\""),
        ("80", "1.5", "\"1.5\""),
        ("80", "true", "\"true\""),
        ("1.5", "2", "\"2\""),
        ("true", "false", "false"),
        ("false", "true", "true"),
        ("true", "1", "\"1\""),
        ("\"x\"", "80", "\"80\""),
        ("null", "80", "\"80\""),
        ("\"x\"", "a\"\n", "\"a\\\"\\n\""),
    ] {
        let text = |value: &str| format!("{{ \"a\" : {value} }}\n");
        assert_eq!(
            put(&text(old), &["a"], value),
            Ok(text(new)),
            "{old} {value}"
        );
    }
}

#[test]
fn what_is_missing_is_added_and_what_holds_more_is_not_written_over() {
    assert_eq!(
        put("{\n  \"a\": 1\n}\n", &["b", "c"], "x"),
        Ok("{\n  \"a\": 1,\n  \"b\": {\n    \"c\": \"x\"\n  }\n}\n".to_owned())
    );
    assert_eq!(
        put("{\"a\": [{\"b\": 1}]}", &["a", "0", "b"], "2"),
        Ok("{\"a\": [{\"b\": 2}]}".to_owned())
    );
    assert_eq!(put("{\"a\": [1]}", &["a", "1"], "2"), Err("no_path"));
    assert_eq!(put("{\"a\": [1]}", &["a", "x"], "2"), Err("mismatch"));
    assert_eq!(put("{\"a\": 1}", &["a", "b"], "2"), Err("mismatch"));
    for held in ["{}", "[]"] {
        let error = set(&format!("\n{{\"a\": {held}}}"), &["a"], "2", Limits::new()).unwrap_err();
        assert_eq!(
            (error.reason(), error.at(), error.line(), error.column()),
            (Kind::NotScalar, Some(7), Some(2), Some(7))
        );
        assert_eq!(error.path().map(<[String]>::len), Some(1));
    }
}

#[test]
fn a_file_is_held_to_the_limits_as_it_is_read_and_as_it_is_written() {
    let text = "{\"a\": \"x\"}\n";
    let kind = |limits, value| set(text, &["a"], value, limits).map_err(|error| error.kind());
    let limits = Limits::new().bytes(12);
    assert_eq!(kind(limits, "xy"), Ok("{\"a\": \"xy\"}\n".to_owned()));
    assert_eq!(kind(limits, "xyz"), Err("too_large"));
    assert_eq!(kind(limits.bytes(10), "x"), Err("too_large"));
    let read = |limits| get(text, &["a"], limits).map_err(|error| error.kind());
    assert_eq!(read(limits.bytes(10)), Err("too_large"));
    assert_eq!(read(limits.lines(0)), Err("too_many_lines"));
    let error = get("{\n\"a\" 1}", &["a"], Limits::new()).unwrap_err();
    assert_eq!(
        (error.kind(), error.line(), error.column(), error.path()),
        ("unexpected", Some(2), Some(5), None)
    );
    assert_eq!(put("{", &["a"], "x"), Err("end"));
    // An edit past the bytes is refused as a file past them is, where the
    // edit is.
    let error = set(text, &["a"], "xyz", limits).unwrap_err();
    assert_eq!(
        (error.reason(), error.at(), error.line(), error.column()),
        (Kind::TooLarge { most: 12 }, Some(7), Some(1), Some(8))
    );
    // Its column is counted on the line a lone `\r` starts, as the reader
    // counts its lines.
    let error = set("{\r\"a\": \"x\"}\n", &["a"], "xy", limits).unwrap_err();
    assert_eq!(
        (error.reason(), error.at(), error.line(), error.column()),
        (Kind::TooLarge { most: 12 }, Some(8), Some(2), Some(7))
    );
}

#[test]
fn keys_added_under_a_wide_indentation_stop_at_the_bytes() {
    // The file indents by half its bytes, so each key added is indented as
    // wide as the file, and wider: what is written stops once it passes the
    // bytes, and is refused for them.
    let text = format!("{{\n{}\"a\": 1\n}}\n", " ".repeat(500_000));
    let names: Vec<String> = (0..60).map(|name| format!("k{name}")).collect();
    let mut path = vec!["b"];
    path.extend(names.iter().map(String::as_str));
    let error = set(&text, &path, "1", Limits::new()).unwrap_err();
    let limit = Limits::new().most_bytes();
    assert_eq!(error.reason(), Kind::TooLarge { most: limit });
}

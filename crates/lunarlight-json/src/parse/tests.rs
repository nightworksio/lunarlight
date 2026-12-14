use super::*;
use crate::{Limits, Node, Step, Value};

fn refused(text: &str) -> (Kind, usize, usize) {
    let error = parse(text, &Options::new()).expect_err("it is refused");
    (error.reason(), error.at(), error.line())
}

#[test]
fn every_byte_is_kept_where_it_was() {
    for text in [
        "{}",
        " { } \n",
        "\u{feff}{\r\n\t\"a\" :  \"\\u00e9\\/\" ,\r\n\r\n\t\"b\": [1, {\"c\": \"d\"} ]\r\n}\r\n",
        "{\"a\":1e999,\"a\":null,\"c\":{\"d\":true,\"e\":{}}}",
        "\t\n\r 0 \t\n\r",
        "[-0.0e-0, 1E+2, 123456789012345678901234567890]",
    ] {
        let document = parse(text, &Options::new()).expect("it is JSON");
        let root = document.root();
        let before = text.get(..root.span().start).unwrap_or_default();
        let after = text.get(root.span().end..).unwrap_or_default();
        let trimmed = text
            .trim_start_matches('\u{feff}')
            .trim_matches(['\t', '\n', '\r', ' ']);
        assert_eq!(root.raw(), trimmed, "{text:?}");
        assert_eq!(format!("{before}{}{after}", root.raw()), text);
    }
}

#[test]
fn every_kind_of_value_is_read() {
    let text = r#"[null, true, false, -1.5e3, "a\tb", [], {}, {"k": [0]}]"#;
    let document = parse(text, &Options::new()).expect("it is JSON");
    let values: Vec<String> = document
        .nodes()
        .map(|node| match node.value() {
            Value::Null => "null".to_owned(),
            Value::Bool(value) => value.to_string(),
            Value::Number(number) => format!("#{number}"),
            Value::String(text) => format!("{text:?}"),
            Value::Array(array) => format!("[{}]", array.len()),
            Value::Object(object) => format!("{{{}}}", object.len()),
        })
        .collect();
    assert_eq!(
        values,
        [
            "[8]",
            "null",
            "true",
            "false",
            "#-1.5e3",
            "\"a\\tb\"",
            "[0]",
            "{0}",
            "{1}",
            "[1]",
            "#0"
        ]
    );
}

#[test]
fn a_scalar_may_be_the_whole_document() {
    for (text, span) in [
        ("1", 0..1),
        (" \"a\" ", 1..4),
        ("null\n", 0..4),
        ("\u{feff}true", 3..7),
    ] {
        let document = parse(text, &Options::new()).expect("it is JSON");
        assert_eq!(document.root().span(), span, "{text:?}");
    }
}

#[test]
fn what_is_not_json_is_refused_with_where_and_on_which_line() {
    for (text, refusal) in [
        ("", (Kind::End, 0, 1)),
        ("  \n", (Kind::End, 3, 2)),
        ("\u{feff}", (Kind::End, 3, 1)),
        ("{\n\"a\" 1\n\n}", (Kind::Unexpected, 6, 2)),
        ("{\n\"a\": }", (Kind::Unexpected, 7, 2)),
        ("{\n\"a\": \"b}", (Kind::End, 10, 2)),
        ("{\"a\": 1,\n}", (Kind::Unexpected, 9, 2)),
        ("{\"a\": 1\n\"b\": 2}", (Kind::Unexpected, 8, 2)),
        ("{}\n\n{}", (Kind::Trailing, 4, 3)),
        ("[1,]", (Kind::Unexpected, 3, 1)),
        ("[1 2]", (Kind::Unexpected, 3, 1)),
        ("[1}", (Kind::Unexpected, 2, 1)),
        ("{\"a\":1]", (Kind::Unexpected, 6, 1)),
        ("{1: 2}", (Kind::Unexpected, 1, 1)),
        ("{'a': 2}", (Kind::Unexpected, 1, 1)),
        ("{\"a\"", (Kind::End, 4, 1)),
        ("{\"a\":", (Kind::End, 5, 1)),
        ("[", (Kind::End, 1, 1)),
        ("[1", (Kind::End, 2, 1)),
        ("{", (Kind::End, 1, 1)),
        ("tru", (Kind::Unexpected, 0, 1)),
        ("nul", (Kind::Unexpected, 0, 1)),
        ("fals", (Kind::Unexpected, 0, 1)),
        ("True", (Kind::Unexpected, 0, 1)),
        ("nulll", (Kind::Trailing, 4, 1)),
        ("[01]", (Kind::Number, 1, 1)),
        ("-", (Kind::Number, 0, 1)),
        ("[1.]", (Kind::Number, 1, 1)),
        ("+1", (Kind::Unexpected, 0, 1)),
        (".5", (Kind::Unexpected, 0, 1)),
        ("[\"\\x\"]", (Kind::Escape, 2, 1)),
        ("\"\\ud800\"", (Kind::Surrogate, 1, 1)),
        ("\"a\tb\"", (Kind::Control, 2, 1)),
        ("{\"a\nb\": 1}", (Kind::Control, 3, 1)),
        ("1 2", (Kind::Trailing, 2, 1)),
        ("\u{feff}\u{feff}1", (Kind::Unexpected, 3, 1)),
        ("[1,\u{a0}2]", (Kind::Unexpected, 3, 1)),
        ("/* */ 1", (Kind::Unexpected, 0, 1)),
    ] {
        assert_eq!(refused(text), refusal, "{text:?}");
    }
}

#[test]
fn a_text_longer_than_the_limit_is_refused_before_it_is_read() {
    let options = Options::new().limits(Limits::default().bytes(3).depth(128));
    let error = parse("[1, 2]", &options).expect_err("it is too long");
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooLarge { limit: 3 }, 3)
    );
    let error = parse("!!!!", &options).expect_err("it is too long");
    assert_eq!(error.reason(), Kind::TooLarge { limit: 3 });
    assert!(parse("[1]", &options).is_ok());
}

#[test]
fn arrays_and_objects_are_only_so_deep() {
    let deep = |depth: usize| "{\"a\":".repeat(depth - 1) + "{}" + &"}".repeat(depth - 1);
    let error = parse(&deep(129), &Options::new()).expect_err("it is too deep");
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (Kind::TooDeep { limit: 128 }, 128 * 5, 1)
    );
    assert!(parse(&deep(128), &Options::new()).is_ok());
    let error = parse(&deep(100_000), &Options::new()).expect_err("it is too deep");
    assert_eq!(error.reason(), Kind::TooDeep { limit: 128 });
    let flat = Options::new().limits(Limits::default().bytes(64).depth(0));
    assert!(parse("1", &flat).is_ok());
    assert_eq!(
        parse("[]", &flat).expect_err("it is too deep").reason(),
        Kind::TooDeep { limit: 0 }
    );
    let options = Options::new().limits(Limits::default().bytes(64).depth(2));
    assert!(parse("[[], {}, [1]]", &options).is_ok());
    let error = parse("[[[]]]", &options).expect_err("it is too deep");
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooDeep { limit: 2 }, 2),
        "at the bracket that goes too deep"
    );
}

#[test]
fn the_space_before_each_member_begins_after_its_comma() {
    let text = "\u{feff} [ 1 ,\n 2 ]";
    let document = parse(text, &Options::new()).expect("it is JSON");
    let gaps: Vec<usize> = document.nodes().map(|node| node.slot().gap).collect();
    assert_eq!(gaps, [3, 5, 9]);
}

#[test]
fn repeated_keys_are_listed_in_the_order_the_later_ones_are_written() {
    let text = r#"{"a": 1, "a": 2, "b": {"x": 1, "x": 2}}"#;
    let document = parse(text, &Options::new()).expect("it is JSON");
    let later: Vec<Option<&str>> = document
        .duplicates()
        .map(|(_, later): (Node<'_>, Node<'_>)| later.key().map(|key| key.name()))
        .collect();
    assert_eq!(later, [Some("a"), Some("x")]);
    // Keys are compared by what they say.
    let text = r#"{"\u00e9": 1, "é": 2}"#;
    let document = parse(text, &Options::new()).expect("it is JSON");
    assert_eq!(document.duplicates().count(), 1);
    assert_eq!(
        document.find(&[Step::Key("é")]).map(|node| node.raw()),
        Some("2")
    );
}

#[test]
fn a_reader_is_held_to_its_limits_and_options_in_the_document() {
    let options = Options::new().limits(Limits::default().bytes(10).depth(3));
    let document = parse("[]", &options).expect("it is JSON");
    assert_eq!(document.limits, Limits::default().bytes(10).depth(3));
}

#[test]
fn a_unique_reader_refuses_a_key_twice_at_the_first_later_key() {
    let refused = |text: &str| {
        let error = parse_unique(text, &Options::new()).expect_err("a key twice");
        (error.reason(), error.at(), error.line())
    };
    // The later of the first pair, by where it is written, deep or not.
    assert_eq!(
        refused("{\"a\": {\"x\": 1,\n \"x\": 2}, \"a\": 3}"),
        (Kind::Repeated, 16, 2)
    );
    assert_eq!(
        refused(r#"{"a": 1, "b": 2, "a": 3}"#),
        (Kind::Repeated, 17, 1)
    );
    // Keys are compared by what they say, as `parse` compares them.
    assert_eq!(
        refused(r#"[{"\u00e9": 1, "é": 2}]"#),
        (Kind::Repeated, 15, 1)
    );
    // One key in each of two objects is no key twice.
    let read = parse_unique(r#"[{"a": 1}, {"a": 2}]"#, &Options::new()).expect("each once");
    assert_eq!(read.root().children().count(), 2);
    assert!(read.duplicates().next().is_none());
}

#[test]
fn a_unique_reader_is_held_to_the_limits_before_it_looks_for_a_key_twice() {
    let options = Options::new().limits(Limits::default().bytes(20).depth(2));
    let error = parse_unique(r#"{"a": 1, "a": 2, "b": 3}"#, &options).expect_err("too long");
    assert_eq!(error.reason(), Kind::TooLarge { limit: 20 });
    let error = parse_unique(r#"{"a":[[1]],"a":1}"#, &options).expect_err("too deep");
    assert_eq!(error.reason(), Kind::TooDeep { limit: 2 });
    let error = parse_unique("{\"a\": 1, \"a\"", &Options::new()).expect_err("not JSON");
    assert_eq!(error.reason(), Kind::End);
    let read = parse_unique(r#"{"a": [1], "b": 2}"#, &options).expect("within");
    assert_eq!(read.limits, Limits::default().bytes(20).depth(2));
}

#[test]
fn bytes_are_read_as_one_object_with_each_key_once() {
    let options = Options::new().limits(Limits::default().bytes(16).depth(2));
    let refused = |bytes: &[u8]| {
        let error = parse_object(bytes, &options).expect_err("refused");
        (error.reason(), error.at(), error.line())
    };
    let read = parse_object(b"\xEF\xBB\xBF {\"a\": [1]}", &options).expect("an object");
    assert_eq!(read.root().span(), 4..14);
    assert_eq!(read.limits, Limits::default().bytes(16).depth(2));
    // Past the limit, before a byte is read, whatever the bytes are.
    assert_eq!(
        refused(b"{\"a\": \"\xFF\", \"b\": 1}"),
        (Kind::TooLarge { limit: 16 }, 16, 1)
    );
    // A byte that is no part of a character, where it stands.
    assert_eq!(refused(b"{\n\"\xC3\": 1}"), (Kind::Unexpected, 3, 2));
    assert_eq!(refused(b"{\"a\": 1, \"a\": 2}"), (Kind::Repeated, 9, 1));
    assert_eq!(
        refused(b"{\"a\": [[1]]}"),
        (Kind::TooDeep { limit: 2 }, 7, 1)
    );
    assert_eq!(refused(b"{\"a\": 1"), (Kind::End, 7, 1));
    // Any other value is no object, at where it starts.
    assert_eq!(refused(b"\n [1]"), (Kind::NotAnObject, 2, 2));
    assert_eq!(refused(b"null"), (Kind::NotAnObject, 0, 1));
}

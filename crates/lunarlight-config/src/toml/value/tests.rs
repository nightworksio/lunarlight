use super::*;

#[test]
fn a_value_is_written_as_toml_writes_it() {
    let list = Value::List(vec![
        Value::Integer(-3),
        Value::Bool(true),
        Value::Text("a".to_owned()),
        Value::List(Vec::new()),
    ]);
    assert_eq!(list.written(false), "[-3, true, \"a\", []]");
    assert_eq!(Value::Bool(false).written(false), "false");
    assert_eq!(
        Value::Integer(i64::MIN).written(true),
        "-9223372036854775808"
    );
    assert_eq!(Value::List(Vec::new()).written(true), "[]");
}

#[test]
fn a_text_is_escaped_where_it_must_be() {
    let written = |text: &str| Value::Text(text.to_owned()).written(false);
    assert_eq!(written(""), "\"\"");
    assert_eq!(written("say \"hi\" \\ é😀"), r#""say \"hi\" \\ é😀""#);
    assert_eq!(
        written("\u{8}\t\n\u{c}\r\u{0}\u{1b}\u{1f}\u{7f} \u{80}"),
        "\"\\b\\t\\n\\f\\r\\u0000\\u001B\\u001F\\u007F \u{80}\""
    );
}

#[test]
fn a_text_keeps_single_quotes_only_where_they_hold_it() {
    let literal = |text: &str| Value::Text(text.to_owned()).written(true);
    assert_eq!(literal(r"C:\path"), r"'C:\path'");
    assert_eq!(literal("a\tb"), "'a\tb'");
    assert_eq!(literal(""), "''");
    // A quote, a line end or another control character cannot be in one.
    assert_eq!(literal("it's"), "\"it's\"");
    assert_eq!(literal("a\nb"), "\"a\\nb\"");
    assert_eq!(literal("a\u{7f}"), "\"a\\u007F\"");
    // An item of a list is always in double quotes.
    let list = Value::List(vec![Value::Text("x".to_owned())]);
    assert_eq!(list.written(true), "[\"x\"]");
}

#[test]
fn a_control_character_is_one_below_a_space_but_the_tab_and_del() {
    let controls: Vec<u8> = (0..=u8::MAX).filter(|&byte| control(byte)).collect();
    let mut expected: Vec<u8> = (0..0x20).filter(|&byte| byte != b'\t').collect();
    expected.push(0x7f);
    assert_eq!(controls, expected);
}

#[test]
fn a_key_is_bare_where_it_can_be_and_quoted_otherwise() {
    assert_eq!(key("a-B_9"), "a-B_9");
    assert_eq!(key(""), "\"\"");
    assert_eq!(key("a.b"), "\"a.b\"");
    assert_eq!(key("a b"), "\"a b\"");
    assert_eq!(key("é"), "\"é\"");
    assert_eq!(key("\"q\""), r#""\"q\"""#);
    assert_eq!(dotted(&["a", "b.c", "1"]), "a.\"b.c\".1");
    let bare: Vec<u8> = (0..=u8::MAX).filter(|&byte| bare_key(byte)).collect();
    let mut expected: Vec<u8> = (b'0'..=b'9')
        .chain(b'A'..=b'Z')
        .chain(b'a'..=b'z')
        .collect();
    expected.extend(*b"-_");
    expected.sort_unstable();
    assert_eq!(bare, expected);
}

#[test]
fn an_integer_is_read_as_toml_reads_one() {
    let read = [
        ("0", Some(0)),
        ("+0", Some(0)),
        ("-0", Some(0)),
        ("42", Some(42)),
        ("+42", Some(42)),
        ("-17", Some(-17)),
        ("1_000", Some(1000)),
        ("5_349_221", Some(5_349_221)),
        ("0xDEAD_beef", Some(0xdead_beef)),
        ("0o755", Some(0o755)),
        ("0b1101", Some(0b1101)),
        ("9223372036854775807", Some(i64::MAX)),
        ("-9223372036854775808", Some(i64::MIN)),
        ("0x7FFFFFFFFFFFFFFF", Some(i64::MAX)),
        // Past 64 bits, or no integer as TOML writes one.
        ("9223372036854775808", None),
        ("-9223372036854775809", None),
        ("0xFFFFFFFFFFFFFFFF", None),
        ("012", None),
        ("-012", None),
        ("00", None),
        ("1__0", None),
        ("_1", None),
        ("1_", None),
        ("0x", None),
        ("0x_1", None),
        ("-0x1", None),
        ("+0b1", None),
        ("0b2", None),
        ("0o8", None),
        ("0xG", None),
        ("1.5", None),
        ("1e3", None),
        ("inf", None),
        ("", None),
        ("-", None),
        ("+", None),
        ("++1", None),
        ("1979-05-27", None),
        ("0X1", None),
    ];
    for (word, expected) in read {
        assert_eq!(integer(word), expected, "{word}");
    }
}

#[test]
fn debug_names_the_kind_and_not_the_value() {
    let shown = [
        Value::Text("hunter2".to_owned()),
        Value::Integer(7),
        Value::Bool(true),
        Value::List(vec![Value::Text("hunter2".to_owned())]),
    ]
    .iter()
    .map(|value| format!("{value:?}"))
    .collect::<Vec<_>>();
    assert_eq!(shown, ["Text", "Integer", "Bool", "List"]);
}

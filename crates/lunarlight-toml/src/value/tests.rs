use super::*;

#[test]
fn a_value_is_written_as_toml_writes_it() {
    let list = Value::List(vec![
        Value::Integer(-3),
        Value::Bool(true),
        Value::Text("a".to_owned()),
        Value::List(Vec::new()),
    ]);
    assert_eq!(list.written(Scalar::Basic), "[-3, true, \"a\", []]");
    assert_eq!(Value::Bool(false).written(Scalar::Basic), "false");
    assert_eq!(
        Value::Integer(i64::MIN).written(Scalar::Literal),
        "-9223372036854775808"
    );
    assert_eq!(Value::List(Vec::new()).written(Scalar::Literal), "[]");
}

#[test]
fn a_text_is_escaped_where_it_must_be() {
    let written = |text: &str| Value::Text(text.to_owned()).written(Scalar::Basic);
    assert_eq!(written(""), "\"\"");
    assert_eq!(written("say \"hi\" \\ é😀"), r#""say \"hi\" \\ é😀""#);
    assert_eq!(
        written("\u{8}\t\n\u{c}\r\u{0}\u{1b}\u{1f}\u{7f} \u{80}"),
        "\"\\b\\t\\n\\f\\r\\u0000\\u001B\\u001F\\u007F \u{80}\""
    );
}

#[test]
fn a_text_of_several_lines_keeps_its_three_quotes() {
    let basic = |text: &str| Value::Text(text.to_owned()).written(Scalar::MultiBasic);
    let literal = |text: &str| Value::Text(text.to_owned()).written(Scalar::MultiLiteral);
    assert_eq!(basic("a\nb"), "\"\"\"\na\nb\"\"\"");
    assert_eq!(literal("a\nb"), "'''\na\nb'''");
    // A line feed first is kept: the one after the quotes is not read.
    assert_eq!(basic("\na"), "\"\"\"\n\na\"\"\"");
    // A quote is escaped only where it would close the string: the third
    // in a row, and the last.
    assert_eq!(
        basic("\"a\"\n\"\"\"\""),
        "\"\"\"\n\"a\"\n\"\"\\\"\\\"\"\"\""
    );
    assert_eq!(
        basic("a\\\n\t\r\u{1}"),
        "\"\"\"\na\\\\\n\\t\\r\\u0001\"\"\""
    );
    // Each run of quotes is counted from its first: a quote after another
    // character, or the fourth of six, starts a run again.
    assert_eq!(basic("\"a\"b\"\nx"), "\"\"\"\n\"a\"b\"\nx\"\"\"");
    assert_eq!(
        basic("\"\"\"\"\"\"\nx"),
        "\"\"\"\n\"\"\\\"\"\"\\\"\nx\"\"\""
    );
    // What three single quotes cannot hold is written in three double.
    assert_eq!(literal("it'''s\nx"), "\"\"\"\nit'''s\nx\"\"\"");
    assert_eq!(literal("x\nit'"), "\"\"\"\nx\nit'\"\"\"");
    assert_eq!(literal("x\n\r"), "\"\"\"\nx\n\\r\"\"\"");
    assert_eq!(literal("x\n\ty"), "'''\nx\n\ty'''");
    // A text of one line is written on one, whatever held it.
    assert_eq!(basic("a"), "\"a\"");
    assert_eq!(literal("a"), "\"a\"");
    let list = Value::List(vec![Value::Text("x\ny".to_owned())]);
    assert_eq!(list.written(Scalar::MultiBasic), "[\"x\\ny\"]");
}

#[test]
fn a_text_keeps_single_quotes_only_where_they_hold_it() {
    let literal = |text: &str| Value::Text(text.to_owned()).written(Scalar::Literal);
    assert_eq!(literal(r"C:\path"), r"'C:\path'");
    assert_eq!(literal("a\tb"), "'a\tb'");
    assert_eq!(literal(""), "''");
    // A quote, a line end or another control character cannot be in one.
    assert_eq!(literal("it's"), "\"it's\"");
    assert_eq!(literal("a\nb"), "\"a\\nb\"");
    assert_eq!(literal("a\u{7f}"), "\"a\\u007F\"");
    // An item of a list is always in double quotes.
    let list = Value::List(vec![Value::Text("x".to_owned())]);
    assert_eq!(list.written(Scalar::Literal), "[\"x\"]");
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
        Value::Table(vec![(
            "token".to_owned(),
            Value::Text("hunter2".to_owned()),
        )]),
        inline(&[("secret", Value::Text("hunter2".to_owned()))]),
    ]
    .iter()
    .map(|value| format!("{value:?}"))
    .collect::<Vec<_>>();
    assert_eq!(
        shown,
        ["Text", "Integer", "Bool", "List", "Table", "Inline"]
    );
}

/// A table of `entries`, in their order, for the tests of this module and
/// of the file the tables are written into.
pub(crate) fn table(entries: &[(&str, Value)]) -> Value {
    Value::Table(
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    )
}

/// An inline table of `entries`, in their order.
pub(crate) fn inline(entries: &[(&str, Value)]) -> Value {
    let Value::Table(entries) = table(entries) else {
        unreachable!("a table is made of the entries");
    };
    Value::Inline(entries)
}

#[test]
fn a_table_is_written_in_braces_in_one_line() {
    assert_eq!(table(&[]).written(Scalar::Basic), "{}");
    let nested = table(&[
        ("a b", Value::Integer(1)),
        ("t", table(&[("x", Value::List(vec![table(&[])]))])),
        ("s", Value::Text("it's".to_owned())),
        ("p", Value::Text("plain".to_owned())),
    ]);
    assert_eq!(
        nested.written(Scalar::Literal),
        "{ \"a b\" = 1, t = { x = [{}] }, s = \"it's\", p = \"plain\" }"
    );
}

#[test]
fn a_table_or_a_list_of_tables_is_written_as_sections() {
    let sections = |value: &Value, keys: &[&str]| {
        let mut keys: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
        let mut out = String::new();
        value.sections_within(&mut keys, "\r\n", usize::MAX, &mut out);
        out
    };
    let value = table(&[
        ("sub", table(&[("k", Value::Bool(true))])),
        ("x", Value::Integer(1)),
        (
            "items",
            Value::List(vec![table(&[("i", Value::Integer(1))]), table(&[])]),
        ),
    ]);
    assert_eq!(
        sections(&value, &["a", "b c"]),
        "[a.\"b c\"]\r\nx = 1\r\n\r\n[a.\"b c\".sub]\r\nk = true\r\n\r\n\
         [[a.\"b c\".items]]\r\ni = 1\r\n\r\n[[a.\"b c\".items]]\r\n"
    );
    // Only a table, and a list of nothing but tables, is sectioned.
    for (value, sectioned) in [
        (table(&[]), true),
        (Value::List(vec![table(&[])]), true),
        (Value::List(Vec::new()), false),
        (Value::List(vec![table(&[]), Value::Integer(1)]), false),
        (Value::Integer(1), false),
    ] {
        assert_eq!(value.sectioned(), sectioned, "{value:?}");
        if !sectioned {
            assert_eq!(sections(&value, &["a"]), "");
        }
    }
}

#[test]
fn sections_are_written_only_until_they_pass_the_bytes() {
    let written = |value: &Value, most: usize| {
        let mut out = String::new();
        value.sections_within(&mut vec!["a".to_owned()], "\n", most, &mut out);
        out
    };
    // A table's own tables stop once what is written is longer than
    // `most`: as long as it, the next is written still.
    let tables = table(&[("b", table(&[])), ("c", table(&[]))]);
    assert_eq!(written(&tables, 4), "[a]\n\n[a.b]\n");
    assert_eq!(written(&tables, 11), "[a]\n\n[a.b]\n\n[a.c]\n");
    // A list of tables stops so between its items.
    let items = Value::List(vec![table(&[]), table(&[]), table(&[])]);
    assert_eq!(written(&items, 0), "[[a]]\n");
    assert_eq!(written(&items, 6), "[[a]]\n\n[[a]]\n");
    // What a table within them writes counts towards the bytes as theirs
    // does.
    let within = table(&[("b", table(&[("c", table(&[])), ("d", table(&[]))]))]);
    assert_eq!(written(&within, 19), "[a]\n\n[a.b]\n\n[a.b.c]\n");
    assert_eq!(written(&within, 20), "[a]\n\n[a.b]\n\n[a.b.c]\n\n[a.b.d]\n");
    let held = Value::List(vec![
        table(&[("c", table(&[]))]),
        table(&[("c", table(&[]))]),
    ]);
    assert_eq!(written(&held, 5), "[[a]]\n");
    assert_eq!(written(&held, 6), "[[a]]\n\n[a.c]\n");
}

#[test]
fn a_key_held_twice_is_named_by_its_path_within_the_value() {
    let one = Value::Integer(1);
    assert_eq!(
        table(&[("a", one.clone()), ("b", one.clone())]).repeated(),
        None
    );
    assert_eq!(one.repeated(), None);
    assert_eq!(
        table(&[("a", one.clone()), ("b", one.clone()), ("a", one.clone())]).repeated(),
        Some(vec!["a".to_owned()])
    );
    let deep = Value::List(vec![
        table(&[]),
        table(&[("t", table(&[("k", one.clone()), ("k", one)]))]),
    ]);
    assert_eq!(
        deep.repeated(),
        Some(vec!["1".to_owned(), "t".to_owned(), "k".to_owned()])
    );
}

#[test]
fn an_inline_table_is_written_in_braces_wherever_it_goes() {
    let one = Value::Integer(1);
    assert_eq!(inline(&[]).written(Scalar::Basic), "{}");
    assert_eq!(
        inline(&[("secret", Value::Text("NAME".to_owned()))]).written(Scalar::Literal),
        "{ secret = \"NAME\" }"
    );
    // It is never a section, and nor is a list of them.
    let sections = |value: &Value| {
        let mut out = String::new();
        value.sections_within(&mut vec!["a".to_owned()], "\n", usize::MAX, &mut out);
        out
    };
    for value in [
        inline(&[("k", one.clone())]),
        Value::List(vec![inline(&[])]),
        Value::List(vec![table(&[]), inline(&[])]),
    ] {
        assert!(!value.sectioned(), "{value:?}");
        assert_eq!(sections(&value), "");
    }
    // Within a table written as sections, it is a line of its key.
    let held = table(&[
        ("write", inline(&[("token", one.clone())])),
        ("routes", Value::List(vec![inline(&[("id", one.clone())])])),
    ]);
    assert_eq!(
        sections(&held),
        "[a]\nwrite = { token = 1 }\nroutes = [{ id = 1 }]\n"
    );
    // A key held twice is named as in any table.
    assert_eq!(
        Value::List(vec![inline(&[("k", one.clone()), ("k", one.clone())])]).repeated(),
        Some(vec!["0".to_owned(), "k".to_owned()])
    );
    assert_eq!(inline(&[("k", one)]).repeated(), None);
}

#[test]
fn an_inline_table_says_what_a_table_of_its_keys_says() {
    let one = Value::Integer(1);
    let entries = [("a", one.clone()), ("b", table(&[("c", one.clone())]))];
    assert_eq!(inline(&entries), table(&entries));
    assert_eq!(table(&entries), inline(&entries));
    assert_eq!(inline(&entries), inline(&entries));
    assert_ne!(inline(&entries), inline(&entries[..1]));
    assert_ne!(inline(&entries), table(&entries[1..]));
    assert_ne!(inline(&[]), Value::List(Vec::new()));
    // Every other kind is equal to its own kind alone, holding the same.
    let kinds = [
        Value::Text("1".to_owned()),
        one.clone(),
        Value::Bool(true),
        Value::List(vec![one]),
        table(&[]),
    ];
    for (index, mine) in kinds.iter().enumerate() {
        for (other, theirs) in kinds.iter().enumerate() {
            assert_eq!(mine == theirs, index == other, "{mine:?} {theirs:?}");
        }
    }
    assert_ne!(Value::Text("1".to_owned()), Value::Text("2".to_owned()));
    assert_ne!(Value::Integer(1), Value::Integer(2));
    assert_ne!(Value::Bool(true), Value::Bool(false));
    assert_ne!(
        Value::List(Vec::new()),
        Value::List(vec![Value::Bool(true)])
    );
}

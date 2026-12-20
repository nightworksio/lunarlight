use super::*;

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

#[test]
fn a_key_is_read_and_written_as_qt_escapes_it() {
    assert_eq!(unescaped_key("WebUI\\Port"), "WebUI/Port");
    assert_eq!(unescaped_key("my%20key%3D%U00E9%U20ac"), "my key=é€");
    assert_eq!(unescaped_key("100%"), "100%");
    assert_eq!(unescaped_key("%zz%2"), "%zz%2");
    assert_eq!(unescaped_key("%Ud83d%Ude00"), "\u{1F600}");
    assert_eq!(unescaped_key("%Ud800"), "\u{FFFD}");
    assert_eq!(escaped_key("WebUI/Port"), "WebUI\\Port");
    assert_eq!(escaped_key("my key=é€_-.9"), "my%20key%3D%E9%U20AC_-.9");
    assert_eq!(escaped_key("\u{1F600}"), "%UD83D%UDE00");
}

#[test]
fn a_value_is_read_with_qt_s_escapes() {
    assert_eq!(
        unescaped(r"a\tb\nc\\d\x41\101\'\?\q"),
        text("a\tb\nc\\dAA'?")
    );
    assert_eq!(unescaped(r"\x20ac\x1"), text("€\u{1}"));
    assert_eq!(
        unescaped(r"\xd83d\xde00 \xd800"),
        text("\u{1F600} \u{FFFD}")
    );
    assert_eq!(unescaped(r"a\xZ"), text("aZ"));
    assert_eq!(unescaped("a\\\nb"), text("ab"));
    assert_eq!(unescaped("a\\\r\nb"), text("ab"));
    assert_eq!(unescaped(r"\0"), text("\0"));
    assert_eq!(
        unescaped(r"\x12345"),
        text("\u{2345}"),
        "a code wraps at 16 bits"
    );
}

#[test]
fn spaces_are_dropped_at_the_edges_but_where_quoted_or_escaped() {
    assert_eq!(unescaped("  a b  "), text("a b"));
    assert_eq!(unescaped("\" a \"  "), text(" a "));
    assert_eq!(unescaped(r"a\t  "), text("a\t"));
    assert_eq!(unescaped("a  \\"), text("a  "));
    assert_eq!(unescaped(r"a \x20"), text("a  "));
    assert_eq!(unescaped("x\"y\"z"), text("xyz"));
    assert_eq!(unescaped(""), text(""));
}

#[test]
fn a_comma_outside_quotes_makes_a_list() {
    assert_eq!(
        unescaped("a, b ,c"),
        Value::List(vec![text("a"), text("b"), text("c")])
    );
    assert_eq!(unescaped("\"a, b\""), text("a, b"));
    assert_eq!(
        unescaped("\"a \", b"),
        Value::List(vec![text("a "), text("b")])
    );
    assert_eq!(
        unescaped("a,,"),
        Value::List(vec![text("a"), text(""), text("")])
    );
    assert_eq!(
        unescaped("@Size(1 2), @@x"),
        Value::List(vec![Value::Size(1, 2), text("@x")])
    );
}

#[test]
fn an_at_sign_says_a_type() {
    assert_eq!(
        unescaped("@ByteArray(c2FsdA==:aGFzaA==)"),
        Value::Bytes(b"c2FsdA==:aGFzaA==".to_vec())
    );
    assert_eq!(
        unescaped(r"@ByteArray(\xff\0\x20ac)"),
        Value::Bytes(vec![0xFF, 0, b'?'])
    );
    assert_eq!(unescaped(r"@String(a\0b)"), text("a\0b"));
    assert_eq!(
        unescaped(r"@Variant(\0\0\0\x7f)"),
        Value::Kept("@Variant(\0\0\0\u{7f})".to_owned())
    );
    assert_eq!(
        unescaped("@DateTime(x)"),
        Value::Kept("@DateTime(x)".to_owned())
    );
    assert_eq!(unescaped("@Rect(1 -2 +3 x)"), Value::Rect(1, -2, 3, 0));
    assert_eq!(unescaped("@Rect(1 2 3)"), text("@Rect(1 2 3)"));
    assert_eq!(unescaped("@Size(1)2)"), Value::Size(1, 12));
    assert_eq!(unescaped("@Point(9999999999 7)"), Value::Point(0, 7));
    assert_eq!(unescaped("@Invalid()"), Value::Invalid);
    assert_eq!(unescaped("@@Invalid()"), text("@Invalid()"));
    assert_eq!(unescaped("@Unknown(1)"), text("@Unknown(1)"));
    assert_eq!(unescaped("@ByteArray(open"), text("@ByteArray(open"));
    // A type is read only where its parenthesis is closed, a kept one too.
    assert_eq!(unescaped("@Variant(open"), text("@Variant(open"));
}

#[test]
fn a_value_is_written_as_qt_writes_it() {
    let written = |value: &Value| escaped(value).unwrap();
    assert_eq!(written(&text("plain")), "plain");
    assert_eq!(written(&text("a=b;c,d")), "\"a=b;c,d\"");
    assert_eq!(written(&text(" lead")), "\" lead\"");
    assert_eq!(written(&text("say \"hi\" \\ é")), "say \\\"hi\\\" \\\\ é");
    assert_eq!(
        written(&text("\u{7}\u{8}\u{c}\n\r\t\u{b}\u{1}a\u{7f}")),
        "\\a\\b\\f\\n\\r\\t\\v\\x1\\x61\u{7f}"
    );
    assert_eq!(written(&text("\0")), "@String(\\0)");
    assert_eq!(written(&text("\0")), "@String(\\0)");
    assert_eq!(written(&text("\u{0}1")), "@String(\\0\\x31)");
    assert_eq!(written(&text("@home")), "@@home");
    assert_eq!(
        written(&Value::Bytes(vec![b's', 0xE9, 0, b'1'])),
        "@ByteArray(s\\xe9\\0\\x31)"
    );
    assert_eq!(written(&Value::Rect(1, -2, 3, 4)), "@Rect(1 -2 3 4)");
    assert_eq!(written(&Value::Size(1, 2)), "@Size(1 2)");
    assert_eq!(written(&Value::Point(1, 2)), "@Point(1 2)");
    assert_eq!(written(&Value::Invalid), "@Invalid()");
    assert_eq!(
        written(&Value::Kept("@Variant(\0\u{e9})".to_owned())),
        "@Variant(\\0\\xe9)"
    );
    assert_eq!(written(&Value::List(Vec::new())), "@Invalid()");
    assert_eq!(
        written(&Value::List(vec![text("a b"), text("c,d"), Value::Invalid])),
        "a b, \"c,d\", @Invalid()"
    );
    assert_eq!(
        escaped(&Value::List(vec![Value::List(Vec::new())])),
        Err(Nested)
    );
}

#[test]
fn what_is_written_reads_back_as_itself() {
    for value in [
        text("a=b;c,d"),
        text(" x \" \\ \n\0 1 @a"),
        text("@a"),
        text("é€\u{1F600}"),
        Value::Bytes((0..=255).collect()),
        Value::Rect(1, -2, 3, 4),
        Value::List(vec![text("a"), text(" b, "), Value::Size(1, 2)]),
        Value::Invalid,
    ] {
        assert_eq!(unescaped(&escaped(&value).unwrap()), value, "{value:?}");
    }
}

#[test]
fn a_value_shows_its_kind_and_not_what_it_says() {
    let shown: Vec<String> = [
        text("x"),
        Value::List(Vec::new()),
        Value::Bytes(Vec::new()),
        Value::Rect(0, 0, 0, 0),
        Value::Size(0, 0),
        Value::Point(0, 0),
        Value::Invalid,
        Value::Kept(String::new()),
    ]
    .iter()
    .map(|value| format!("{value:?}"))
    .collect();
    assert_eq!(
        shown,
        [
            "Text", "List", "Bytes", "Rect", "Size", "Point", "Invalid", "Kept"
        ]
    );
}

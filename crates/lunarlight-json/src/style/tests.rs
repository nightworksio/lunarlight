use super::*;
use crate::{Indent, LineEnd, parse};

fn style(text: &str) -> Style<'_> {
    parse(text, &Options::new()).expect("it is JSON").style
}

fn spelled(style: &Style<'_>, value: &New<'_>, lead: &str) -> String {
    let mut out = String::new();
    style.spell(value, lead, &mut out);
    out
}

#[test]
fn the_layout_is_that_of_the_first_member_of_the_document_s_value() {
    for (text, lead, indent, colon) in [
        ("{\n  \"a\": 1\n}", "\n", "  ", ": "),
        ("{\r\n\t\"a\" :1}", "\r\n", "\t", " :"),
        ("{\n\n    \"a\":1}", "\n", "    ", ":"),
        ("{\"a\": 1}", "", "", ": "),
        ("{ \"a\"  :  1 }", "", " ", "  :  "),
        ("[\n 1,\n {\"a\":2}\n]", "\n", " ", ":"),
        ("[ 1 ]", "", " ", ": "),
        ("{}", "\n", "  ", ": "),
        ("\"a\"", "\n", "  ", ": "),
        ("{\r\n}", "\r\n", "  ", ": "),
        ("[\n]", "\n", "  ", ": "),
    ] {
        let style = style(text);
        assert_eq!(
            (style.lead(), style.indent().as_ref(), style.colon),
            (lead, indent, colon),
            "{text:?}"
        );
    }
}

#[test]
fn the_caller_s_layout_is_for_a_document_that_shows_none() {
    let options = Options::new()
        .indent(Indent::spaces(4).unwrap())
        .line_end(LineEnd::CrLf);
    let style = |text| parse(text, &options).expect("it is JSON").style;
    let shown = style("{}");
    assert_eq!((shown.lead(), shown.indent().as_ref()), ("\r\n", "    "));
    // A line end of the document's own wins.
    let shown = style("{}\n");
    assert_eq!((shown.lead(), shown.indent().as_ref()), ("\n", "    "));
    let shown = style("{\"a\":1}");
    assert_eq!((shown.lead(), shown.indent().as_ref()), ("", ""));
}

#[test]
fn the_comma_is_what_follows_the_first_comma_on_one_line() {
    for (text, comma) in [
        ("[1, 2]", Some(" ")),
        ("[1,2]", Some("")),
        ("[1,\n2, 3]", Some(" ")),
        ("[1,\n 2]", None),
        ("{\"a\": [1]}", None),
        ("{\"a\": 1,  \"b\": 2}", Some("  ")),
    ] {
        assert_eq!(style(text).comma, comma, "{text:?}");
    }
}

#[test]
fn what_the_document_escapes_and_never_writes_as_it_is_is_escaped() {
    let quote = |text: &str, value: &str| style(text).quote(value);
    assert_eq!(quote("[\"a\"]", "é/<"), "\"é/<\"");
    assert_eq!(quote("[\"\\u00e9\"]", "é😀"), "\"\\u00e9\\ud83d\\ude00\"");
    assert_eq!(quote("[\"\\u00E9\"]", "é"), "\"\\u00E9\"");
    assert_eq!(quote("[\"\\u00E9\\u00e9\"]", "é"), "\"\\u00e9\"");
    // A character beyond ASCII written as itself anywhere says it is not
    // escaped.
    assert_eq!(quote("[\"\\u00e9\", \"é\"]", "à"), "\"à\"");
    assert_eq!(quote("[\"\\/\"]", "a/b"), "\"a\\/b\"");
    assert_eq!(quote("[\"\\u002f\"]", "a/b"), "\"a\\u002fb\"");
    assert_eq!(quote("[\"\\/\", \"/\"]", "a/b"), "\"a/b\"");
    assert_eq!(
        quote("[\"\\u003c\\u003e\\u0026\"]", "<a&b>"),
        "\"\\u003ca\\u0026b\\u003e\""
    );
    assert_eq!(quote("[\"\\u003c\", \"<\"]", "<"), "\"<\"");
    // Neither an escaped letter nor an escaped control says anything.
    assert_eq!(quote("[\"\\u0061\\u001b\"]", "aé"), "\"aé\"");
}

#[test]
fn what_json_asks_to_be_escaped_always_is() {
    let style = style("[]");
    assert_eq!(
        style.quote("\"\\\n\r\t\u{8}\u{c}\u{0}\u{1f}\u{7f}"),
        "\"\\\"\\\\\\n\\r\\t\\b\\f\\u0000\\u001f\u{7f}\""
    );
    assert_eq!(style.quote(" "), "\" \"");
    assert_eq!(style.quote("/"), "\"/\"");
    let upper = super::tests::style("[\"\\u00AB\"]");
    assert_eq!(upper.quote("\u{1b}"), "\"\\u001B\"");
}

#[test]
fn a_scalar_is_written_as_json_writes_it() {
    let style = style("[]");
    for (value, written) in [
        (New::Null, "null"),
        (New::Bool(true), "true"),
        (New::Bool(false), "false"),
        (New::number("-1.5e3").unwrap(), "-1.5e3"),
        (New::String("a\"b"), "\"a\\\"b\""),
        (New::Array(vec![]), "[]"),
        (New::Object(vec![]), "{}"),
    ] {
        assert_eq!(spelled(&style, &value, "\n  "), written);
    }
}

#[test]
fn an_array_or_object_is_laid_out_as_the_document_lays_out_its_own() {
    let value = New::Object(vec![
        (
            "a",
            New::Array(vec![New::number("1").unwrap(), New::Object(vec![])]),
        ),
        ("b", New::Object(vec![("c", New::Null)])),
    ]);
    let pretty = style("{\n  \"x\" : 1\n}");
    assert_eq!(
        spelled(&pretty, &value, "\n  "),
        "{\n    \"a\" : [\n      1,\n      {}\n    ],\n    \"b\" : {\n      \"c\" : null\n    }\n  }"
    );
    let inline = style("{ \"x\":1 }");
    assert_eq!(
        spelled(&inline, &value, " "),
        "{ \"a\":[ 1, {} ], \"b\":{ \"c\":null } }"
    );
    let compact = style("{\"x\": 1}");
    assert_eq!(
        spelled(&compact, &value, ""),
        "{\"a\": [1,{}],\"b\": {\"c\": null}}"
    );
}

#[test]
fn a_value_nested_very_deep_is_written_without_a_call_for_each_level() {
    let mut value = New::Null;
    for _ in 0..100_000 {
        value = New::Array(vec![value]);
    }
    let written = spelled(&style("[1]"), &value, "");
    while let New::Array(mut items) = value {
        value = items.pop().unwrap_or(New::Null);
    }
    assert_eq!(written, "[".repeat(100_000) + "null" + &"]".repeat(100_000));
}

#[test]
fn a_chain_puts_each_key_within_the_one_before() {
    let pretty = style("{\n\t\"x\": 1\n}");
    let mut out = String::new();
    pretty.chain(&["a", "b"], &New::String("c"), "\n\t", usize::MAX, &mut out);
    assert_eq!(out, "{\n\t\t\"a\": {\n\t\t\t\"b\": \"c\"\n\t\t}\n\t}");
    let mut out = String::new();
    pretty.chain(&[], &New::Null, "\n\t", usize::MAX, &mut out);
    assert_eq!(out, "null");
}

#[test]
fn what_is_added_is_written_only_until_it_passes_the_bytes() {
    let pretty = style("{\n\t\"x\": 1\n}");
    // A chain stops before a key once what is written is longer than
    // `most`: as long as it, the key is written still.
    let chained = |most| {
        let mut out = String::new();
        pretty.chain(&["a", "b"], &New::String("c"), "\n\t", most, &mut out);
        out
    };
    assert_eq!(chained(0), "{\n\t\t\"a\": ");
    assert_eq!(chained(8), "{\n\t\t\"a\": ");
    assert_eq!(
        chained(9),
        "{\n\t\t\"a\": {\n\t\t\t\"b\": \"c\"\n\t\t}\n\t}"
    );
    // What the value writes counts towards the bytes as the keys do.
    let listed = |most| {
        let mut out = String::new();
        let value = New::Array(vec![New::number("1").unwrap(), New::number("2").unwrap()]);
        pretty.chain(&["a"], &value, "\n\t", most, &mut out);
        out
    };
    assert_eq!(listed(9), "{\n\t\t\"a\": [\n\t}");
    assert_eq!(listed(10), "{\n\t\t\"a\": [\n\t\t\t1\n\t}");
    // A value stops so before an element or a member.
    let spelled = |most| {
        let mut out = String::new();
        let value = New::Array(vec![New::number("1").unwrap(), New::number("2").unwrap()]);
        pretty.spell_within(&value, "\n\t", most, &mut out);
        out
    };
    assert_eq!(spelled(0), "[");
    assert_eq!(spelled(1), "[\n\t\t1");
    assert_eq!(spelled(5), "[\n\t\t1,\n\t\t2");
}

#[test]
fn inside_and_end_follow_the_lead_where_it_has_a_line_end() {
    let style = style("{\n  \"x\": 1\n}");
    assert_eq!(style.inside("\n  "), "\n    ");
    assert_eq!(style.end("\n  "), "\n  ");
    assert_eq!(style.inside(" "), "  ");
    assert_eq!(style.end(" "), "  ");
}

#[test]
fn a_line_is_what_follows_the_last_line_end() {
    for (space, last) in [
        ("", ""),
        ("  ", "  "),
        ("\n", "\n"),
        ("\n\n  ", "\n  "),
        ("\r\n\r\n\t", "\r\n\t"),
        ("\r\n", "\r\n"),
        (" \n ", "\n "),
        ("\r \n", "\n"),
    ] {
        assert_eq!(line(space), last, "{space:?}");
    }
}

#[test]
fn only_ascii_punctuation_but_quote_and_backslash_has_a_bit() {
    assert_eq!(punctuation(b'/'), 1 << b'/');
    assert_eq!(punctuation(b'~'), 1 << b'~');
    assert_eq!(punctuation(b'!'), 1 << b'!');
    for byte in [b'"', b'\\', b'a', b'0', b' ', 0x1f, 0x7f, 0x80, 0xff] {
        assert_eq!(punctuation(byte), 0, "{byte}");
    }
    assert_eq!(ascii('a'), Some(b'a'));
    assert_eq!(ascii('\u{7f}'), Some(0x7f));
    assert_eq!(ascii('é'), None);
    assert_eq!(ascii('€'), None);
}

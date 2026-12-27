use lunarlight_json::{Options, parse};

use super::canonical;

/// The canonical form of the JSON `text`, as text.
fn of(text: &str) -> Option<String> {
    let document = parse(text, &Options::new()).unwrap();
    canonical(&document.root()).map(|bytes| String::from_utf8(bytes).unwrap())
}

#[test]
fn a_value_is_written_with_no_space_and_its_members_sorted() {
    let text =
        "{ \"b\": [ 1, -20, 0, true, false, null, [], {} ],\n \"a\": { \"y\": \"\", \"x\": 7 } }";
    let written = r#"{"a":{"x":7,"y":""},"b":[1,-20,0,true,false,null,[],{}]}"#;
    assert_eq!(of(text).as_deref(), Some(written));
}

/// By the bytes of the keys, where RFC 8785 sorts by their UTF-16: U+FF5E
/// stands before U+1F600 here and after it there.
#[test]
fn members_are_sorted_by_the_bytes_of_their_keys() {
    let written = "{\"B\":1,\"a\":2,\"\u{ff5e}\":3,\"\u{1f600}\":4}";
    let text = "{\"\u{1f600}\":4,\"\u{ff5e}\":3,\"a\":2,\"B\":1}";
    assert_eq!(of(text).as_deref(), Some(written));
}

/// Nothing but the quote and the backslash is escaped, so a key in PEM is
/// written over its lines.
#[test]
fn a_text_is_written_as_its_bytes() {
    let text = r#""a\n\t\u0000\u00e9\/\"\\""#;
    assert_eq!(of(text).as_deref(), Some("\"a\n\t\0é/\\\"\\\\\""));
}

#[test]
fn a_number_that_is_not_whole_has_no_form() {
    for text in [
        "1.0",
        "1e3",
        "1E3",
        "-0",
        "-0.5",
        "[1, 2.5]",
        "{\"a\": 1.5}",
    ] {
        assert_eq!(of(text), None, "{text}");
    }
    let long = "123456789012345678901234567890";
    assert_eq!(of(long).as_deref(), Some(long));
}

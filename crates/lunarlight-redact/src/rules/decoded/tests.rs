use super::*;
use crate::keys::Keys;
use crate::report::Report;
use crate::testing::{known, looks};

fn rules(values: &[&str]) -> Rules {
    Rules::new(
        "[X]",
        &known(values),
        false,
        Keys::none(),
        Vec::new(),
        None,
        None,
    )
    .unwrap()
}

fn redacted(rules: &Rules, text: &str) -> (String, Report) {
    let mut report = Report::default();
    let redacted = rules.redacted(text.as_bytes(), 0, &mut report).map_or_else(
        || text.to_owned(),
        |bytes| String::from_utf8(bytes).unwrap(),
    );
    (redacted, report)
}

/// What `line` reads as with `escapes`, and where each byte was read from.
fn read(escapes: Escapes, line: &str) -> Option<(Vec<u8>, Vec<Range<usize>>)> {
    escapes
        .reading(line.as_bytes())
        .map(|reading| (reading.bytes, reading.from))
}

fn bytes(escapes: Escapes, line: &str) -> Option<Vec<u8>> {
    read(escapes, line).map(|(bytes, _)| bytes)
}

#[test]
fn a_percent_escape_is_read_in_either_case() {
    let percent = bytes(Escapes::Percent, "a%2fb%2F%3d+").unwrap();
    assert_eq!(percent, b"a/b/=+");
    let form = bytes(Escapes::Form, "a%2fb%2F%3d+").unwrap();
    assert_eq!(form, b"a/b/= ");
    assert_eq!(bytes(Escapes::Percent, "%ff%00"), Some(vec![0xff, 0]));
}

#[test]
fn what_is_no_escape_is_read_as_it_is() {
    assert_eq!(bytes(Escapes::Percent, "%"), None);
    assert_eq!(bytes(Escapes::Percent, "%4"), None);
    assert_eq!(bytes(Escapes::Percent, "%4g%g4 100%"), None);
    assert_eq!(bytes(Escapes::Percent, "%%41").unwrap(), b"%A");
    assert_eq!(bytes(Escapes::Percent, "a+b"), None);
    assert_eq!(bytes(Escapes::Form, "a+b").unwrap(), b"a b");
    assert_eq!(bytes(Escapes::Json, "\\x\\u12\\u12g4\\"), None);
    assert_eq!(bytes(Escapes::Json, "%41+"), None);
}

#[test]
fn json_escapes_are_read_as_a_json_string_writes_them() {
    let json = bytes(Escapes::Json, r#"\"\\\/\b\f\n\r\t\u0041\u00e9\u00E9"#).unwrap();
    assert_eq!(json, "\"\\/\u{8}\u{c}\n\r\tAéé".as_bytes());
    // Two backslashes are one, and what follows them is a letter.
    assert_eq!(bytes(Escapes::Json, r"\\n").unwrap(), b"\\n");
}

#[test]
fn a_pair_of_surrogates_is_one_character_and_half_of_one_is_read_as_it_is() {
    let pair = read(Escapes::Json, r"a\ud83d\ude00b").unwrap();
    assert_eq!(pair.0, "a😀b".as_bytes());
    assert_eq!(pair.1, [0..1, 1..13, 1..13, 1..13, 1..13, 13..14]);
    assert_eq!(
        bytes(Escapes::Json, r"\uDBFF\uDFFF").unwrap(),
        "\u{10ffff}".as_bytes()
    );
    assert_eq!(
        bytes(Escapes::Json, r"\uD800\uDC00").unwrap(),
        "\u{10000}".as_bytes()
    );
    // Half a pair alone, or with a half of its own kind, is no character.
    for alone in [
        r"\ud83d",
        r"\ude00",
        r"\ud83d\ud83d",
        r"\udc00\udc00",
        r"\ud83dx\ude00",
    ] {
        assert_eq!(bytes(Escapes::Json, alone), None, "{alone}");
    }
    // The character either side of the halves is one.
    assert_eq!(
        bytes(Escapes::Json, r"\ud7ff\ue000").unwrap(),
        "\u{d7ff}\u{e000}".as_bytes()
    );
    // A second half that is none is a character of its own.
    assert_eq!(
        bytes(Escapes::Json, r"\ud83d\ue000").unwrap(),
        "\\ud83d\u{e000}".as_bytes()
    );
}

#[test]
fn each_byte_read_is_where_it_was_read_from() {
    let (bytes, from) = read(Escapes::Percent, "a%41bc").unwrap();
    assert_eq!(bytes, b"aAbc");
    assert_eq!(from, [0..1, 1..4, 4..5, 5..6]);
    let (bytes, from) = read(Escapes::Json, r"\u00e9\n").unwrap();
    assert_eq!(bytes, "é\n".as_bytes());
    assert_eq!(from, [0..6, 0..6, 6..8]);
}

#[test]
fn a_reading_that_is_another_is_read_once() {
    assert_eq!(readings(b"plain").len(), 0);
    // The form's reading of a line with no `+` is the URL's.
    assert_eq!(readings(b"a%41").len(), 1);
    assert_eq!(readings(b"a+%41").len(), 2);
    assert_eq!(readings(br"a+%41\u0041").len(), 3);
}

#[test]
fn a_line_without_an_escape_is_read_once() {
    let (known, none) = (rules(&["secret"]), rules(&[]));
    let plain = "a plain line ".repeat(8);
    let read = |rules: &Rules, text: &str| looks(|| drop(redacted(rules, text)));
    assert_eq!(read(&known, &plain), read(&none, &plain));
    let escaped = "a%20plain+line\\n".repeat(8);
    assert!(read(&known, &escaped) > read(&none, &escaped));
}

#[test]
fn a_value_escaped_by_any_encoder_is_removed() {
    // Python's quote keeps `/`; encodeURIComponent keeps `!*'()`; .NET
    // writes the digits in lower case.
    let rules = rules(&["wJalr/K7MDENG+bPxRfi", "pa$$w!rd", "p/ss"]);
    for (text, expected) in [
        ("k=wJalr/K7MDENG%2BbPxRfi&x", "k=[X]&x"),
        ("pw=pa%24%24w!rd", "pw=[X]"),
        ("p%2fss and p%2Fss", "[X] and [X]"),
        (r#"{"s":"p\/ss"}"#, r#"{"s":"[X]"}"#),
        ("q=wJalr%2FK7MDENG%2bbPxRfi", "q=[X]"),
    ] {
        assert_eq!(redacted(&rules, text).0, expected, "{text}");
    }
}

#[test]
fn a_form_space_and_a_json_character_are_the_value_s_own() {
    let rules = rules(&["a b", "é!"]);
    assert_eq!(redacted(&rules, "x=a+b").0, "x=[X]");
    assert_eq!(redacted(&rules, "x=a%20b").0, "x=[X]");
    assert_eq!(redacted(&rules, r#""\u00e9\u0021""#).0, r#""[X]""#);
    assert_eq!(redacted(&rules, "%C3%A9%21").0, "[X]");
}

#[test]
fn a_value_found_as_it_is_and_decoded_is_counted_once() {
    let rules = rules(&["secret"]);
    let (text, report) = redacted(&rules, "secret%20secret");
    assert_eq!(text, "[X]%20[X]");
    assert_eq!(report.count("known"), 2);
}

#[test]
fn an_escape_that_breaks_a_line_reads_no_line_into_another() {
    let rules = rules(&["a\\\nb"]);
    assert_eq!(redacted(&rules, "a\\\nb").0, "[X]");
    let rules = self::rules(&["\nb"]);
    // A `\` at the end of a line escapes no break.
    assert_eq!(redacted(&rules, "a\\\nb").0, "a\\[X]");
    assert_eq!(redacted(&rules, "a\\nb").0, "a[X]");
}

#[test]
fn a_marker_or_what_is_no_known_value_is_not_read_in_a_reading() {
    let rules = rules(&["secret"]);
    // A marker escaped is no wall, and none is counted for it.
    let (text, report) = redacted(&rules, "%5BX%5D secre%74");
    assert_eq!(text, "%5BX%5D [X]");
    assert_eq!(report.count("known"), 1);
}

#[test]
fn a_quiet_place_is_between_two_escapes_in_every_reading() {
    assert_eq!(quiet(b"abc", 2), 2);
    assert_eq!(quiet(b"abc", 9), 3);
    assert_eq!(quiet(b"", 0), 0);
    assert_eq!(quiet(b"a%41b", 2), 1);
    assert_eq!(quiet(b"a%41b", 3), 1);
    assert_eq!(quiet(b"a%41b", 4), 4);
    assert_eq!(quiet(br"\\n", 1), 0);
    assert_eq!(quiet(br"\\n", 2), 2);
    assert_eq!(quiet(br"a\u0041b", 6), 1);
    assert_eq!(quiet(br"a\u0041b", 7), 7);
    assert_eq!(quiet(br"\ud83d\ude00", 11), 0);
    assert_eq!(quiet(br"\ud83d\ude00", 12), 12);
    // A `\` before a `%` is no escape, and the `%` begins one.
    assert_eq!(quiet(br"\%41", 1), 1);
    assert_eq!(quiet(br"\%41", 3), 1);
}

#[test]
fn a_stream_of_known_values_lets_go_between_two_escapes() {
    let rules = rules(&["a"]);
    // The reach of one byte: six for an escape of it, the longest escape and
    // the marker.
    assert_eq!(rules.reach(), 21);
    let at = |text: String| rules.settled(text.as_bytes(), 0, 0);
    assert_eq!(at(format!("x%41{}", "x".repeat(19))), 1);
    assert_eq!(at(format!("x%41{}", "x".repeat(21))), 4);
    assert_eq!(at(format!("x\\\\{}", "x".repeat(20))), 1);
    // A lone `\` escapes nothing, and the text may be cut after it.
    assert_eq!(at(format!("x\\{}", "x".repeat(21))), 2);
    // With nothing to look for, nothing is held.
    assert_eq!(self::rules(&[]).settled(b"x%41", 0, 0), 4);
}

use std::borrow::Cow;

use super::*;

#[test]
fn a_line_end_or_a_tab_in_a_string_is_written_as_its_escape() {
    assert_eq!(
        repaired("{\"a\": \"one\ntwo\r\nthree\tfour\"}"),
        "{\"a\": \"one\\ntwo\\r\\nthree\\tfour\"}"
    );
    // The first character changed may be the first of the text after a
    // quote, or come after characters of more than one byte.
    assert_eq!(repaired("\"\n\""), "\"\\n\"");
    assert_eq!(repaired("\"é\tü\""), "\"é\\tü\"");
}

#[test]
fn outside_a_string_nothing_is_changed() {
    let text = "{\n\t\"a\":\r\n [1,\t2]\n}\n";
    assert!(matches!(repaired(text), Cow::Borrowed(read) if read == text));
    assert!(matches!(repaired(""), Cow::Borrowed("")));
    // After a string closes, its line ends are the text's own again.
    assert_eq!(repaired("[\"a\",\n\"b\n\"]"), "[\"a\",\n\"b\\n\"]");
}

#[test]
fn an_escaped_quote_does_not_end_a_string() {
    assert_eq!(repaired("\"a\\\"\n\""), "\"a\\\"\\n\"");
    // An escaped backslash does not escape the quote after it.
    assert_eq!(repaired("[\"a\\\\\",\n\"b\"]"), "[\"a\\\\\",\n\"b\"]");
    // A backslash keeps the character after it as it is, a line end too.
    assert_eq!(repaired("\"a\\\nb\""), "\"a\\\nb\"");
    assert_eq!(repaired("\"a\\\nb\n\""), "\"a\\\nb\\n\"");
}

#[test]
fn a_string_the_text_ends_in_is_repaired_to_its_end() {
    assert_eq!(repaired("\"a\nb"), "\"a\\nb");
    assert_eq!(repaired("\"a\\"), "\"a\\");
}

#[test]
fn every_other_control_character_is_left_for_the_reader_to_refuse() {
    let text = "\"a\u{0}b\u{8}c\u{1f}\"";
    assert!(matches!(repaired(text), Cow::Borrowed(_)));
}

use super::*;

#[test]
fn each_kind_has_a_name_and_a_message() {
    let kinds = [
        (Kind::End, "end", "the text ends before the value does"),
        (
            Kind::Unexpected,
            "unexpected",
            "a character stands where JSON allows none",
        ),
        (
            Kind::Number,
            "number",
            "a number is not written as JSON writes one",
        ),
        (
            Kind::Escape,
            "escape",
            "a string holds a backslash that starts no escape",
        ),
        (
            Kind::Surrogate,
            "surrogate",
            "an escape names half of a character",
        ),
        (
            Kind::Control,
            "control",
            "a string holds a control character unescaped",
        ),
        (Kind::Trailing, "trailing", "something follows the value"),
        (
            Kind::TooLarge { limit: 3 },
            "too_large",
            "the text is longer than 3 bytes",
        ),
        (
            Kind::TooLarge { limit: 1 },
            "too_large",
            "the text is longer than 1 byte",
        ),
        (
            Kind::TooDeep { limit: 2 },
            "too_deep",
            "the text nests deeper than 2",
        ),
        (
            Kind::TooWide { limit: 16 },
            "too_wide",
            "an indent is wider than 16 spaces",
        ),
        (Kind::NoPath, "no_path", "the path names no value"),
        (
            Kind::Mismatch,
            "mismatch",
            "the path steps into a value of another kind",
        ),
        (
            Kind::KeyExists,
            "key_exists",
            "the object has that key already",
        ),
        (
            Kind::DuplicateKey,
            "duplicate_key",
            "the object has that key more than once",
        ),
        (
            Kind::Spelling,
            "spelling",
            "the new value is not spelled as JSON spells one",
        ),
        (Kind::Range, "range", "a replacement does not fit the text"),
        (
            Kind::Repeated,
            "repeated",
            "an object has a key more than once",
        ),
        (
            Kind::Overflow,
            "overflow",
            "a number is past the largest double",
        ),
        (
            Kind::Inexact,
            "inexact",
            "an integer reads as a double written otherwise",
        ),
        (Kind::NotAnObject, "not_an_object", "the value is no object"),
    ];
    for (kind, name, message) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.to_string(), message);
    }
}

#[test]
fn an_error_says_its_line_and_where_it_is() {
    let text = "a\nb\r\nc\rd";
    let error = Error::new(Kind::Unexpected, text, 7);
    assert_eq!(error.reason(), Kind::Unexpected);
    assert_eq!(error.at(), 7);
    assert_eq!(error.line(), 4);
    assert_eq!(
        error.to_string(),
        "line 4: a character stands where JSON allows none"
    );
}

#[test]
fn a_line_ends_at_each_kind_of_line_end_and_once_at_crlf() {
    let text = "a\nb\r\nc\rd";
    let lines: Vec<usize> = (0..=text.len())
        .map(|at| Error::new(Kind::End, text, at).line())
        .collect();
    assert_eq!(lines, [1, 1, 2, 2, 2, 3, 3, 4, 4]);
    // Past the end, the last line.
    assert_eq!(Error::new(Kind::End, text, 99).line(), 4);
    assert_eq!(Error::new(Kind::End, "", 0).line(), 1);
}

#[test]
fn an_error_is_debugged_as_its_kind_its_byte_and_its_line() {
    let error = Error::new(Kind::Trailing, "1\n2", 2);
    assert_eq!(
        format!("{error:?}"),
        "Error { kind: Trailing, at: 2, line: 2 }"
    );
    assert_eq!(error.to_string(), "line 2: something follows the value");
}

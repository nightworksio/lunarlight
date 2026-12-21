//! An Android string whose resource is already read.

use super::*;

#[test]
fn a_backslash_and_a_quote_are_themselves() {
    assert_eq!(
        found(Style::AndroidText, r"C:\users %1$s"),
        ["%1$s|positional:1|s|s"]
    );
    assert_eq!(
        refused(Style::Android, r"C:\users %1$s"),
        ("bad_escape", 2..5)
    );
    // The bytes are those of the text, past the character of two.
    let placeholders = android_text(r#"é\n "%s""#).unwrap();
    assert_eq!(placeholders[0].span, 6..8);
    for text in [r"\u0025s", r"trailing \", "", "%% of%n"] {
        assert_eq!(
            found(Style::AndroidText, text),
            Vec::<String>::new(),
            "{text}"
        );
    }
}

#[test]
fn every_character_stands_within_a_placeholder() {
    // Each space is a flag of its own, where a resource has one for a run.
    assert_eq!(found(Style::AndroidText, "%  d"), ["%  d|next:1|  d|d"]);
    for (text, span) in [("%\"s\"", 0..2), ("%\\u0031$s", 0..2), ("%\ns", 0..2)] {
        assert_eq!(
            refused(Style::AndroidText, text),
            ("unknown_conversion", span),
            "{text}"
        );
    }
}

#[test]
fn what_java_and_the_resource_compiler_refuse_is_refused() {
    for (text, kind, span) in [
        ("%s and %d", "not_positional", 0..2),
        ("%<s", "not_positional", 0..2),
        ("%0$s", "bad_position", 0..3),
        ("%1025$s", "too_large", 0..6),
        ("%tq", "unknown_conversion", 0..3),
        ("%.", "unknown_conversion", 0..2),
        ("é%1$", "unterminated", 2..5),
    ] {
        assert_eq!(refused(Style::AndroidText, text), (kind, span), "{text}");
    }
}

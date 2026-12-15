use super::*;
use crate::Limits;

#[test]
fn every_reason_says_why_in_a_sentence_and_quotes_no_pattern() {
    let said = [
        (
            Reason::TooLong { bytes: 9 },
            "it is 9 bytes long, more than is read",
        ),
        (
            Reason::TooManyOwners { owners: 3 },
            "it names 3 owners, more than are read",
        ),
        (
            Reason::TooLong { bytes: 1 },
            "it is 1 byte long, more than is read",
        ),
        (
            Reason::TooManyOwners { owners: 1 },
            "it names 1 owner, more than are read",
        ),
        (
            Reason::Compiled { most: 1 },
            "its pattern compiles to more than 1 byte",
        ),
        (
            Reason::Negated,
            "GitHub does not read a pattern starting with `!`",
        ),
        (
            Reason::EscapedComment,
            "GitHub does not read a pattern starting with `\\#`",
        ),
        (Reason::Class, "GitHub does not read `[ ]` in a pattern"),
        (Reason::Escape, "GitHub does not read `\\` in a pattern"),
        (Reason::NoPath, "the pattern names no path, or holds `//`"),
        (
            Reason::NotAnOwner {
                word: "a\nb".to_owned(),
            },
            "`a\\nb` is no owner GitHub reads: write @login, @org/team or an email address",
        ),
        (Reason::NoOwner, "it names no owner Forgejo reads"),
        (
            Reason::UnclosedHeading,
            "its section heading never closes with `]`",
        ),
        (
            Reason::Replaced { by: 4 },
            "line 4 writes the same pattern in the same section, and GitLab keeps only the last",
        ),
        (
            Reason::Regex {
                why: "a\tb".to_owned(),
            },
            "its pattern is no regular expression that is read: a\\tb",
        ),
        (
            Reason::Compiled { most: 7 },
            "its pattern compiles to more than 7 bytes",
        ),
        (
            Reason::PatternTooLong,
            "its pattern is longer than a glob holds",
        ),
        (
            Reason::EndsReading,
            "it is 64 KiB or longer, and Forgejo reads neither it nor any line after it",
        ),
    ];
    for (reason, sentence) in said {
        assert_eq!(reason.to_string(), sentence, "{}", reason.kind());
    }
    let skipped = Skipped::new(2, Reason::PatternTooLong);
    assert_eq!(skipped.reason().kind(), "pattern_too_long");
    assert_eq!(
        skipped.to_string(),
        "line 2 is skipped: its pattern is longer than a glob holds"
    );
}

#[test]
fn the_default_limits_are_the_new_ones() {
    assert_eq!(Limits::default(), Limits::new());
}

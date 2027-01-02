//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::Message;
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// What is written is the part of the pattern it is about, as somebody wrote it.
pub(crate) fn group(written: &str) -> Message<'_> {
    let english = format!("missing closing ): `{written}`");
    Message::new("re2.group", english)
        .private("written", written)
}

/// A ) ends a part of the pattern, and none is open there. What is written is the whole pattern, as somebody wrote it.
pub(crate) fn opened(written: &str) -> Message<'_> {
    let english = format!("unexpected ): `{written}`");
    Message::new("re2.opened", english)
        .private("written", written)
}

/// A repetition operator is a mark such as * that says how often what is before it is repeated.
pub(crate) fn nested(written: &str) -> Message<'_> {
    let english = format!("invalid nested repetition operator: `{written}`");
    Message::new("re2.nested", english)
        .private("written", written)
}

/// A repetition operator is a mark such as * that says how often what is before it is repeated, and nothing is before this one.
pub(crate) fn argument(written: &str) -> Message<'_> {
    let english = format!("missing argument to repetition operator: `{written}`");
    Message::new("re2.argument", english)
        .private("written", written)
}

/// The count is how often a part of the pattern is repeated, as in a{3}.
pub(crate) fn count(written: &str) -> Message<'_> {
    let english = format!("invalid repeat count: `{written}`");
    Message::new("re2.count", english)
        .private("written", written)
}

/// A capture is a part of the pattern that has a name, by which what it matched is found.
pub(crate) fn capture(written: &str) -> Message<'_> {
    let english = format!("invalid named capture: `{written}`");
    Message::new("re2.capture", english)
        .private("written", written)
}

/// Perl is the name of the language the syntax came from.
pub(crate) fn perl(written: &str) -> Message<'_> {
    let english = format!("invalid or unsupported Perl syntax: `{written}`");
    Message::new("re2.perl", english)
        .private("written", written)
}

/// A backslash gives the character after it another meaning, and none is after this one.
pub(crate) const fn trailing() -> Message<'static> {
    Message::plain("re2.trailing", "trailing backslash at end of expression: ``")
}

/// An escape is a backslash with what is after it.
pub(crate) fn escape(written: &str) -> Message<'_> {
    let english = format!("invalid escape sequence: `{written}`");
    Message::new("re2.escape", english)
        .private("written", written)
}

/// Brackets hold a list of characters, of which one is matched.
pub(crate) fn bracket(written: &str) -> Message<'_> {
    let english = format!("missing closing ]: `{written}`");
    Message::new("re2.bracket", english)
        .private("written", written)
}

/// A character class is a list of characters, of which one is matched, and a range two of them with a hyphen between, as in a-z.
pub(crate) fn class(written: &str) -> Message<'_> {
    let english = format!("invalid character class range: `{written}`");
    Message::new("re2.class", english)
        .private("written", written)
}

/// A Unicode class is a name for many characters, such as all letters.
pub(crate) fn unicode(written: &str) -> Message<'_> {
    let english = format!("Unicode classes are not read: `{written}`");
    Message::new("re2.unicode", english)
        .private("written", written)
}

/// A regular expression is a way to write a pattern texts are matched by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread() -> Sentence<'static> {
    Sentence::plain("re2.explained.unread", "The regular expression cannot be read.")
}

/// RE2 is the name of the syntax a regular expression is read in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmatched() -> Sentence<'static> {
    Sentence::plain("re2.explained.unmatched", "It is not in the syntax of RE2, so nothing was matched by it.")
}

/// The expression is a pattern somebody wrote. The detail is a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_mend() -> Sentence<'static> {
    Sentence::plain("re2.explained.mend", "Mend the part of the expression the detail names.")
}

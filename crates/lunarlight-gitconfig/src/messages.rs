//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The file holds settings of git, a program that keeps every version of a project's files.
pub(crate) fn kind_too_large(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        String::from("the file is larger than 1 byte")
    } else {
        format!("the file is larger than {most} bytes")
    };
    Message::new("gitconfig.kind.too_large", english)
        .public("most", most)
}

/// The settings are in sections, each of which begins with its name in brackets, its header. Git is the name of a program and stays as it is.
pub(crate) const fn kind_header() -> Message<'static> {
    Message::plain("gitconfig.kind.header", "a section's header is not written as git writes one")
}

/// Each line of the file is one of the three.
pub(crate) const fn kind_key() -> Message<'static> {
    Message::plain("gitconfig.kind.key", "a line is not a section's header, a setting or a comment")
}

/// A backslash and the character after it stand for another character. Git is the name of a program and stays as it is.
pub(crate) const fn kind_escape() -> Message<'static> {
    Message::plain("gitconfig.kind.escape", "a value holds a backslash before a character git does not escape")
}

/// The value is that of a setting, which may stand between quotes.
pub(crate) const fn kind_unclosed() -> Message<'static> {
    Message::plain("gitconfig.kind.unclosed", "a value opens a quote its line does not close")
}

/// Git is the name of a program and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("gitconfig.explained.what", "The git config file cannot be read.")
}

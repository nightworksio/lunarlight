//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;
#[cfg(feature = "problem")]
use lunarlight_said::{Says, Sentence, Whole};

/// A comment is text in the source that is not run.
pub(crate) const fn unclosed_comment() -> Message<'static> {
    Message::plain("facts.unclosed.comment", "nothing closes this comment")
}

/// An echo is a part of a template a value is written in place of.
pub(crate) const fn unclosed_echo() -> Message<'static> {
    Message::plain("facts.unclosed.echo", "nothing closes this echo")
}

/// A directive is a command of a template, such as `@if`.
pub(crate) const fn unclosed_directive() -> Message<'static> {
    Message::plain("facts.unclosed.directive", "nothing closes this directive")
}

/// `@verbatim` is a word of the template's language, and stays as it is.
pub(crate) const fn unclosed_verbatim() -> Message<'static> {
    Message::plain("facts.unclosed.verbatim", "nothing closes this `@verbatim`")
}

/// `@php` is a word of the template's language, and stays as it is.
pub(crate) const fn unclosed_php() -> Message<'static> {
    Message::plain("facts.unclosed.php", "nothing closes this `@php`")
}

/// A tag is a mark of HTML, such as `<p>`.
pub(crate) const fn unclosed_tag() -> Message<'static> {
    Message::plain("facts.unclosed.tag", "nothing closes this tag")
}

/// It is said of a part of the source, at its place, that has a start and no end.
pub(crate) const fn unclosed_other() -> Message<'static> {
    Message::plain("facts.unclosed.other", "nothing closes this")
}

/// The source has parts within each other, such as parentheses.
pub(crate) const fn too_deep() -> Message<'static> {
    Message::plain("facts.too_deep", "the code is nested too deep to be read")
}

/// The source has parts within each other, such as parentheses.
pub(crate) const fn too_deep_from_here() -> Message<'static> {
    Message::plain("facts.too_deep_from_here", "the code is nested too deep, and is not read from here on")
}

/// A block is a part of the source that is written in a language of its own.
pub(crate) const fn language() -> Message<'static> {
    Message::plain("facts.language", "the block is in a language that is not read")
}

/// An expression is a part of the source that has a value.
pub(crate) const fn expression() -> Message<'static> {
    Message::plain("facts.expression", "the expression cannot be read")
}

/// The words are those of the program that reads the source's language, in English.
pub(crate) fn parser(words: &str) -> Message<'_> {
    let english = String::from(words);
    Message::new("facts.parser", english)
        .private("words", words)
}

/// The code is a word that stays the same, such as `syntax`. What is one of the messages above.
#[cfg(feature = "problem")]
pub(crate) fn detail<'m>(code: &'m str, what: &'m dyn Says) -> Message<'m> {
    let english = format!("{code}: {what}");
    Message::new("facts.detail", english)
        .public("code", code)
        .public("what", what.said())
}

/// The source is the text of a program.
#[cfg(feature = "problem")]
pub(crate) fn explained_what(line: impl Into<Whole>, column: impl Into<Whole>) -> Sentence<'static> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("The source could not be read at line {line}, column {column}.");
    Sentence::new("facts.explained.what", english)
        .public("line", line)
        .public("column", column)
}

/// The source is the text of a program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("facts.explained.means", "What it holds from there on may be missing from what was read of it.")
}

/// The source is the text of a program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo() -> Sentence<'static> {
    Sentence::plain("facts.explained.todo", "Correct the source there, or leave the file out of what is read.")
}

//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Name, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// It is a file or a value in one. TOML is the name of a format and stays as it is. The reason is the name of a mistake, a word in English.
pub(crate) fn kind_toml(reason: Name) -> Message<'static> {
    let english = format!("it is not read as TOML ({reason})");
    Message::new("catalog.kind.toml", english)
        .public("reason", reason)
}

/// The catalog is the files that hold what a program says to people.
pub(crate) const fn kind_no_file() -> Message<'static> {
    Message::plain("catalog.kind.no_file", "the catalog has no such file")
}

/// A file is named after the language it is in, by the tag of the language, such as pt-BR.
pub(crate) const fn kind_bad_language() -> Message<'static> {
    Message::plain("catalog.kind.bad_language", "it is named after no language as its tag is written")
}

/// A key is the name of a value in the file.
pub(crate) const fn kind_unknown_key() -> Message<'static> {
    Message::plain("catalog.kind.unknown_key", "nothing reads this key here")
}

/// A key is the name of a value in the file.
pub(crate) const fn kind_missing_key() -> Message<'static> {
    Message::plain("catalog.kind.missing_key", "this key is needed and not there")
}

/// A key is the name of a value in the file, which is a text, a list or another type of value.
pub(crate) const fn kind_wrong_type() -> Message<'static> {
    Message::plain("catalog.kind.wrong_type", "the value is of another type than its key takes")
}

/// An id is the name of a message, in parts, and an argument a value the message is given.
pub(crate) const fn kind_bad_name() -> Message<'static> {
    Message::plain("catalog.kind.bad_name", "this is no name of a part of an id or of an argument")
}

/// A key is the name of a value in the file, which has to be one of a few words.
pub(crate) const fn kind_unknown_word() -> Message<'static> {
    Message::plain("catalog.kind.unknown_word", "the word is none of those its key takes")
}

/// The code is a file a program writes of the catalog, and another place in the catalog names the same file.
pub(crate) const fn kind_repeated_file() -> Message<'static> {
    Message::plain("catalog.kind.repeated_file", "the code of another entry is written to this file")
}

/// It is a file of the catalog.
pub(crate) fn kind_too_many_messages(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("it holds more than {limit} messages");
    Message::new("catalog.kind.too_many_messages", english)
        .public("limit", limit)
}

/// The file is one of the catalog.
pub(crate) fn placed_file<'m>(file: &'m str, what: &'m dyn Says) -> Message<'m> {
    let english = format!("{file}: {what}");
    Message::new("catalog.placed.file", english)
        .public("file", file)
        .public("what", what.said())
}

/// The file is one of the catalog, and the line a number.
pub(crate) fn placed_line<'m>(file: &'m str, line: impl Into<Whole>, what: &'m dyn Says) -> Message<'m> {
    let line: Whole = line.into();
    let english = format!("{file}:{line}: {what}");
    Message::new("catalog.placed.line", english)
        .public("file", file)
        .public("line", line)
        .public("what", what.said())
}

/// The path is the names that lead to a value in the file.
pub(crate) fn placed_path<'m>(path: &'m str, what: &'m dyn Says) -> Message<'m> {
    let english = format!("{path}: {what}");
    Message::new("catalog.placed.path", english)
        .public("path", path)
        .public("what", what.said())
}

/// The message catalog is the files that hold what a program says to people.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_file_what() -> Sentence<'static> {
    Sentence::plain("catalog.explained.no_file.what", "A file of the message catalog is missing.")
}

/// The messages are what a program says to people.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_file_means() -> Sentence<'static> {
    Sentence::plain("catalog.explained.no_file.means", "No message was read.")
}

/// catalog.toml and en.toml are the names of two files and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_file_todo() -> Sentence<'static> {
    Sentence::plain("catalog.explained.no_file.todo", "Write catalog.toml, which says what the catalog is of, and en.toml, which holds its messages in English.")
}

/// The message catalog is the files that hold what a program says to people, each named after its language.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_language_what() -> Sentence<'static> {
    Sentence::plain("catalog.explained.bad_language.what", "A file of the message catalog is named after no language.")
}

/// A tag is a short name of a language, such as nl or pt-BR. The two names of files stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_language_todo() -> Sentence<'static> {
    Sentence::plain("catalog.explained.bad_language.todo", "Name it by the language's tag, such as nl.toml or pt-BR.toml.")
}

/// The message catalog is the files that hold what a program says to people.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_many_what() -> Sentence<'static> {
    Sentence::plain("catalog.explained.too_many.what", "A file of the message catalog holds more messages than are read.")
}

/// The message catalog is the files that hold what a program says to people.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten_what() -> Sentence<'static> {
    Sentence::plain("catalog.explained.unwritten.what", "A file of the message catalog is not written as one is.")
}

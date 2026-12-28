//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Name, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The text is the base, or one of the two versions made of it.
pub(crate) const fn kind_too_many_lines() -> Message<'static> {
    Message::plain("merge.kind.too_many_lines", "a text has more lines than are merged")
}

/// A side is one of the two versions made of the base, the text they both began from.
pub(crate) const fn kind_too_many_edits() -> Message<'static> {
    Message::plain("merge.kind.too_many_edits", "a side differs from the base by more lines than are merged")
}

/// What is one of the messages under `kind`. The version is one of the names `base`, `ours` and `theirs`, for the text both began from and the two made of it, and stays as it is.
pub(crate) fn part_of(version: Name, what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{version}: {what}, which is 1 line")
    } else {
        format!("{version}: {what}, which is {most} lines")
    };
    Message::new("merge.part.of", english)
        .public("version", version)
        .public("what", what.said())
        .public("most", most)
}

/// The texts are the base, which both sides began from, and the two versions made of it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("merge.explained.what", "The texts cannot be merged.")
}

/// The texts are the base, which both sides began from, and the two versions made of it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_longer_means() -> Sentence<'static> {
    Sentence::plain("merge.explained.longer.means", "One of the texts has more lines than this application merges.")
}

/// It is said of a text that was too long.
#[cfg(feature = "problem")]
pub(crate) const fn explained_longer_todo() -> Sentence<'static> {
    Sentence::plain("merge.explained.longer.todo", "Check that it is the text you meant, or raise the limit.")
}

/// A side is one of the two versions made of the base, the text they both began from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_apart_means() -> Sentence<'static> {
    Sentence::plain("merge.explained.apart.means", "One side differs from the base by more lines than this application merges.")
}

/// The texts are the base, which both sides began from, and the two versions made of it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_apart_todo() -> Sentence<'static> {
    Sentence::plain("merge.explained.apart.todo", "Check that the three texts are versions of one text, or raise the limit.")
}

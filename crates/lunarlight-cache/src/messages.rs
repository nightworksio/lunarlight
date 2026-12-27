//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A cache keeps values under a key: a kind, whom the value is for and a name. The subject is whoever the value is for.
pub(crate) const fn no_subject() -> Message<'static> {
    Message::plain("cache.no_subject", "a value for one subject is kept under an id, not none")
}

/// A cache keeps values under a key: a kind, whom the value is for and a name. The subject is whoever the value is for.
pub(crate) fn too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a kind, a subject and a name are no more than {most} bytes together");
    Message::new("cache.too_long", english)
        .public("most", most)
}

/// A cache keeps values under a key: a kind, whom the value is for and a name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("cache.explained.means", "Nothing was looked for and nothing was kept.")
}

/// A cache keeps values under a key: a kind, whom the value is for and a name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_subject_what() -> Sentence<'static> {
    Sentence::plain("cache.explained.no_subject.what", "A value for one reader was asked for without saying whom.")
}

/// A cache keeps values under a key: a kind, whom the value is for and a name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_subject_todo() -> Sentence<'static> {
    Sentence::plain("cache.explained.no_subject.todo", "Ask for it with the id of whoever is signed in, and for nobody where no one is.")
}

/// A cache keeps values under a key: a kind, whom the value is for and a name.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_long_what() -> Sentence<'static> {
    Sentence::plain("cache.explained.too_long.what", "The name a value is kept under is too long.")
}

/// A cache keeps values under a key: a kind, whom the value is for and a name. A digest is a short text made of a long one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_long_todo() -> Sentence<'static> {
    Sentence::plain("cache.explained.too_long.todo", "Shorten the name, or name the value by a digest of it.")
}

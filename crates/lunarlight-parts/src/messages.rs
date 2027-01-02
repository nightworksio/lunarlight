//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// It is said of a list of tabs, of which one always shows.
pub(crate) const fn kind_empty() -> Message<'static> {
    Message::plain("parts.kind.empty", "the list has nothing in it")
}

/// A key is the text a row of a list is known by.
pub(crate) const fn kind_twice() -> Message<'static> {
    Message::plain("parts.kind.twice", "a key is in the list twice")
}

/// A row is one line of a list on a page.
pub(crate) const fn kind_many() -> Message<'static> {
    Message::plain("parts.kind.many", "the list has more rows than are held")
}

/// What is a message of its own, such as that a key is in the list twice, and the place the number of the row it is about, counted from 0.
pub(crate) fn placed(what: &dyn Says, place: impl Into<Whole>) -> Message<'_> {
    let place: Whole = place.into();
    let english = format!("{what}, at {place}");
    Message::new("parts.placed", english)
        .public("what", what.said())
        .public("place", place)
}

/// It is said of a list of tabs with no tab in it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_tabs() -> Sentence<'static> {
    Sentence::plain("parts.explained.tabs", "The tabs cannot be shown.")
}

/// It is said of a list of rows on a page, or of its tabs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_list() -> Sentence<'static> {
    Sentence::plain("parts.explained.list", "The list cannot be shown.")
}

/// It is said of a list of rows on a page, or of its tabs, that was to be shown in place of another.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("parts.explained.means", "What was shown before is as it was.")
}

/// A tab is one of a row of buttons, each of which shows a panel of its own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_empty() -> Sentence<'static> {
    Sentence::plain("parts.explained.todo.empty", "Give the tabs at least one tab, or show the page without them.")
}

/// A key is the text a row or a tab is known by.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_twice() -> Sentence<'static> {
    Sentence::plain("parts.explained.todo.twice", "Give each row or tab a key of its own.")
}

/// A row is one line of a list on a page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_many() -> Sentence<'static> {
    Sentence::plain("parts.explained.todo.many", "Show fewer rows at a time, such as those of one page or one filter.")
}

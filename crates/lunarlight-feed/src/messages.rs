//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A feed is a file in which a site lists its newest pages, each an entry. RSS, Atom and JSON Feed are the ways to write one.
///
/// `feed.kind.not_a_feed`
pub(crate) const fn kind_not_a_feed() -> Message<'static> {
    Message::plain("feed.kind.not_a_feed", "the text is no RSS, Atom or JSON Feed")
}

/// A feed is a file in which a site lists its newest pages, each an entry. UTF-8 is the name of an encoding.
///
/// `feed.kind.encoding`
pub(crate) const fn kind_encoding() -> Message<'static> {
    Message::plain("feed.kind.encoding", "the text is not UTF-8")
}

/// A feed is a file in which a site lists its newest pages, each an entry. The fault is a message of its own that says what is wrong with the XML.
///
/// `feed.kind.xml`
pub(crate) fn kind_xml(fault: &dyn Says) -> Message<'_> {
    let english = format!("the XML is not whole: {fault}");
    Message::new("feed.kind.xml", english)
        .public("fault", fault.said())
}

/// A feed is a file in which a site lists its newest pages, each an entry. The fault is a message of its own that says what is wrong with the JSON.
///
/// `feed.kind.json`
pub(crate) fn kind_json(fault: &dyn Says) -> Message<'_> {
    let english = format!("the JSON is not whole: {fault}");
    Message::new("feed.kind.json", english)
        .public("fault", fault.said())
}

/// A feed is a file in which a site lists its newest pages, each an entry.
///
/// `feed.kind.too_large`
pub(crate) fn kind_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("the text is longer than {limit} byte")
    } else {
        format!("the text is longer than {limit} bytes")
    };
    Message::new("feed.kind.too_large", english)
        .public("limit", limit)
}

/// A feed is a file in which a site lists its newest pages, each an entry.
///
/// `feed.kind.too_deep`
pub(crate) fn kind_too_deep(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the text nests deeper than {limit}");
    Message::new("feed.kind.too_deep", english)
        .public("limit", limit)
}

/// A feed is a file in which a site lists its newest pages, each an entry.
///
/// `feed.kind.too_many`
pub(crate) fn kind_too_many(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the feed holds more than {limit} entries");
    Message::new("feed.kind.too_many", english)
        .public("limit", limit)
}

/// The application asks the address of a feed for what is new. The fault is a message of its own that says the line and what is wrong there.
///
/// `feed.poll.unread`
pub(crate) fn poll_unread(fault: &dyn Says) -> Message<'_> {
    let english = format!("a page of the feed is unread: {fault}");
    Message::new("feed.poll.unread", english)
        .public("fault", fault.said())
}

/// The application asks the address of a feed for what is new. The status is the number of an HTTP answer, such as 404.
///
/// `feed.poll.refused`
pub(crate) fn poll_refused(status: impl Into<Whole>) -> Message<'static> {
    let status: Whole = status.into();
    let english = format!("a page of the feed was refused with {status}");
    Message::new("feed.poll.refused", english)
        .public("status", status)
}

/// The application asks the address of a feed for what is new. The reason is the name of what went wrong, such as `TimedOut`.
///
/// `feed.poll.unanswered`
pub(crate) fn poll_unanswered(reason: &str) -> Message<'_> {
    let english = format!("a page of the feed was not answered: {reason}");
    Message::new("feed.poll.unanswered", english)
        .public("reason", reason)
}

/// A feed is a file in which a site lists its newest pages, each an entry.
///
/// `feed.explained.what.not_a_feed`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_not_a_feed() -> Sentence<'static> {
    Sentence::plain("feed.explained.what.not_a_feed", "The address does not answer with a feed.")
}

/// A feed is a file in which a site lists its newest pages, each an entry.
///
/// `feed.explained.what.unread`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_unread() -> Sentence<'static> {
    Sentence::plain("feed.explained.what.unread", "The feed cannot be read.")
}

/// The application asks the address of a feed for what is new. A feed may be cut in pages.
///
/// `feed.explained.what.refused`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_refused() -> Sentence<'static> {
    Sentence::plain("feed.explained.what.refused", "The feed's address refused a page of it.")
}

/// The application asks the address of a feed for what is new.
///
/// `feed.explained.what.unanswered`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_unanswered() -> Sentence<'static> {
    Sentence::plain("feed.explained.what.unanswered", "The feed's address did not answer.")
}

/// The application asks the address of a feed for what is new. The cursor is how far the application has read the feed.
///
/// `feed.explained.means.unpolled`
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_unpolled() -> Sentence<'static> {
    Sentence::plain("feed.explained.means.unpolled", "Nothing of the feed was taken, and its cursor is as it was.")
}

/// A feed is a file in which a site lists its newest pages, each an entry.
///
/// `feed.explained.todo.not_a_feed`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_not_a_feed() -> Sentence<'static> {
    Sentence::plain("feed.explained.todo.not_a_feed", "Check that the address is the feed's, in RSS, Atom or JSON Feed, and not its site's.")
}

/// A feed is a file in which a site lists its newest pages, each an entry. UTF-8 is the name of an encoding.
///
/// `feed.explained.todo.encoding`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_encoding() -> Sentence<'static> {
    Sentence::plain("feed.explained.todo.encoding", "Ask the feed's owner to write it in UTF-8.")
}

/// A feed is a file in which a site lists its newest pages, each an entry. The limit is one of the application.
///
/// `feed.explained.todo.larger`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_larger() -> Sentence<'static> {
    Sentence::plain("feed.explained.todo.larger", "Check that the address is the feed you meant, or raise the limit if it is.")
}

/// The application asks the address of a feed for what is new.
///
/// `feed.explained.todo.refused`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_refused() -> Sentence<'static> {
    Sentence::plain("feed.explained.todo.refused", "Check that the address is still the feed's, and that it may be read as it is asked; a feed gone for good is no longer polled.")
}

/// The application asks the address of a feed for what is new.
///
/// `feed.explained.todo.unanswered`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unanswered() -> Sentence<'static> {
    Sentence::plain("feed.explained.todo.unanswered", "Check that it can be reached from here, then poll again.")
}

//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The session is that of the person who signed in to the page.
pub(crate) const fn kind_ended() -> Message<'static> {
    Message::plain("client.kind.ended", "the session ended")
}

/// The service is what the page asks.
pub(crate) const fn kind_refused() -> Message<'static> {
    Message::plain("client.kind.refused", "the service refused the request")
}

/// The service is what the page asks. There may be no network.
pub(crate) const fn kind_offline() -> Message<'static> {
    Message::plain("client.kind.offline", "the service cannot be reached")
}

/// The service is what the page asks.
pub(crate) const fn kind_unanswered() -> Message<'static> {
    Message::plain("client.kind.unanswered", "the service did not answer")
}

/// The answer is one of the service the page asks, and its type what the page reads it as.
pub(crate) const fn kind_unreadable() -> Message<'static> {
    Message::plain("client.kind.unreadable", "the answer is not of its type")
}

/// The request is one of the page to its service.
pub(crate) const fn kind_unsendable() -> Message<'static> {
    Message::plain("client.kind.unsendable", "the request cannot be sent")
}

/// What is one of the messages under `kind`. The status is the number the service answered with.
pub(crate) fn part_status(what: &dyn Says, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("{what}, with {status}");
    Message::new("client.part.status", english)
        .public("what", what.said())
        .public("status", status)
}

/// What is one of the messages under `kind`, or that within `part.status`. The code is a word of the service's for why it refused.
pub(crate) fn part_code<'m>(what: &'m dyn Says, code: &'m str) -> Message<'m> {
    let english = format!("{what}: {code:?}");
    Message::new("client.part.code", english)
        .public("what", what.said())
        .private("code", code)
}

/// What is one of the messages under `kind`, or that within `part.status`. The reason is a message of its own.
pub(crate) fn part_because<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("client.part.because", english)
        .public("what", what.said())
        .public("reason", reason.said())
}

/// What is one of the messages under `kind`, or that within `part.status`. The line and the column are where in the answer it is off.
pub(crate) fn part_place(what: &dyn Says, line: impl Into<Whole>, column: impl Into<Whole>) -> Message<'_> {
    let line: Whole = line.into();
    let column: Whole = column.into();
    let english = format!("{what}: line {line}, column {column}");
    Message::new("client.part.place", english)
        .public("what", what.said())
        .public("line", line)
        .public("column", column)
}

/// It ends the message `part.because`, and is said of a request.
pub(crate) const fn why_body() -> Message<'static> {
    Message::plain("client.why.body", "its body cannot be written as JSON")
}

/// It ends the message `part.because`, and is said of a request. The address is that of the service, which every request is below.
pub(crate) const fn why_path() -> Message<'static> {
    Message::plain("client.why.path", "its path is not below the address")
}

/// It ends the message `part.because`, and is said of an answer.
pub(crate) const fn why_too_long() -> Message<'static> {
    Message::plain("client.why.too_long", "it is longer than is read")
}

/// A question is a request of the page to its service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("client.explained.what", "A question of the page has no answer.")
}

/// The person is whoever uses the page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_ended_means() -> Sentence<'static> {
    Sentence::plain("client.explained.ended.means", "The person is not signed in, and nothing was done.")
}

/// The person is whoever uses the page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_ended_todo() -> Sentence<'static> {
    Sentence::plain("client.explained.ended.todo", "Have the person sign in, and ask again with what they wrote.")
}

/// The service is what the page asks.
#[cfg(feature = "problem")]
pub(crate) const fn explained_failed_means() -> Sentence<'static> {
    Sentence::plain("client.explained.failed.means", "The service failed, and what was asked for may have been done or not.")
}

/// It is said where a request may have changed something.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsure_todo() -> Sentence<'static> {
    Sentence::plain("client.explained.unsure.todo", "Read what is there before a change is asked for again.")
}

/// It is said of a request the service refused.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_means() -> Sentence<'static> {
    Sentence::plain("client.explained.refused.means", "What was asked for was not done.")
}

/// The service is what the page asks.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("client.explained.refused.todo", "Read what the service said of it, and ask again once that is put right.")
}

/// The request is one of the page to its service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_offline_means() -> Sentence<'static> {
    Sentence::plain("client.explained.offline.means", "The request was not sent, and nothing was done.")
}

/// It is said where a request could not be sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_offline_todo() -> Sentence<'static> {
    Sentence::plain("client.explained.offline.todo", "Ask again once there is a network.")
}

/// It is said of a request that got no answer.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_means() -> Sentence<'static> {
    Sentence::plain("client.explained.unanswered.means", "What was asked for may have been done or not.")
}

/// It is said of a request whose answer could not be read.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_means() -> Sentence<'static> {
    Sentence::plain("client.explained.unreadable.means", "What was asked for may have been done, and its answer is not known.")
}

/// The type is what the page reads an answer as. The page or the service may be an older version than the other.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_todo() -> Sentence<'static> {
    Sentence::plain("client.explained.unreadable.todo", "Have the page and the service agree on the type: one of them is older than the other.")
}

/// The request is one of the page to its service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsendable_means() -> Sentence<'static> {
    Sentence::plain("client.explained.unsendable.means", "The request was not sent, and is not sent as it is written.")
}

/// The question is a request the page makes, and whoever builds the page reads this.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsendable_todo() -> Sentence<'static> {
    Sentence::plain("client.explained.unsendable.todo", "Put right the question where the page writes it.")
}

//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A queue holds messages, each a piece of work the application does later. The reason is in English.
pub(crate) fn unfit(reason: &str) -> Message<'_> {
    let english = format!("the value is not a message its queue takes: {reason}");
    Message::new("queue.unfit", english)
        .private("reason", reason)
}

/// A queue holds messages, each a piece of work the application does later. The reason is in English.
pub(crate) fn unreadable(reason: &str) -> Message<'_> {
    let english = String::from(reason);
    Message::new("queue.unreadable", english)
        .private("reason", reason)
}

/// A queue holds messages, each a piece of work the application does later. The reason is what the queue said, in English.
pub(crate) fn unsent(reason: &str) -> Message<'_> {
    let english = format!("the messages were not sent: {reason}");
    Message::new("queue.unsent", english)
        .private("reason", reason)
}

/// A queue holds messages, each a piece of work the application does later. A consumer is the part of the application that does the work of one queue.
pub(crate) fn doubled(queue: &str) -> Message<'_> {
    let english = format!("the queue {queue} has a consumer already");
    Message::new("queue.doubled", english)
        .public("queue", queue)
}

/// A queue holds messages, each a piece of work the application does later. A consumer is the part of the application that does the work of one queue.
pub(crate) fn unconsumed(queue: &str) -> Message<'_> {
    let english = format!("the queue {queue} has no consumer here");
    Message::new("queue.unconsumed", english)
        .public("queue", queue)
}

/// A queue holds messages, each a piece of work the application does later. To claim a message is to keep it from others while its work is done.
pub(crate) const fn no_visibility() -> Message<'static> {
    Message::plain("queue.no_visibility", "a message is claimed for at least a millisecond")
}

/// A queue holds messages, each a piece of work the application does later. To claim a message is to keep it from others while its work is done. The store is where they are kept.
pub(crate) const fn unproven() -> Message<'static> {
    Message::plain("queue.unproven", "the store does not promise that one of several writers wins, so two consumers could claim one message")
}

/// It stands before what is wrong with the name.
pub(crate) const fn named_queue() -> Message<'static> {
    Message::plain("queue.named.queue", "a queue's name")
}

/// It stands before what is wrong with the name. An id is a text by which one is known.
pub(crate) const fn named_id() -> Message<'static> {
    Message::plain("queue.named.id", "a message's id")
}

/// The name is one of the messages under `named`.
pub(crate) fn misnamed_empty(name: &dyn Says) -> Message<'_> {
    let english = format!("{name} is empty");
    Message::new("queue.misnamed.empty", english)
        .public("name", name.said())
}

/// The name is one of the messages under `named`.
pub(crate) fn misnamed_too_long(name: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = format!("{name} is longer than {most} bytes");
    Message::new("queue.misnamed.too_long", english)
        .public("name", name.said())
        .public("most", most)
}

/// The name is one of the messages under `named`. The byte is a place in it, counted from 0.
pub(crate) fn misnamed_character(name: &dyn Says, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{name} may not hold the byte at {at}");
    Message::new("queue.misnamed.character", english)
        .public("name", name.said())
        .public("at", at)
}

/// A queue holds messages, each a piece of work the application does later.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent() -> Sentence<'static> {
    Sentence::plain("queue.explained.unsent", "The message was not sent, and nothing it asks for is done.")
}

/// A queue holds messages, each a piece of work the application does later.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset() -> Sentence<'static> {
    Sentence::plain("queue.explained.unset", "The application does not run as it was written.")
}

/// A queue holds messages, each a piece of work the application does later.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_what() -> Sentence<'static> {
    Sentence::plain("queue.explained.unfit.what", "A message is not one its queue takes.")
}

/// A queue holds messages, each a piece of work the application does later. A try is one time its work is begun.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_means() -> Sentence<'static> {
    Sentence::plain("queue.explained.unfit.means", "Its work is not done, and it is set aside after its tries.")
}

/// A queue holds messages, each a piece of work the application does later.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_todo() -> Sentence<'static> {
    Sentence::plain("queue.explained.unfit.todo", "Send the message as the version of the application that reads it writes it.")
}

/// A queue holds messages, each a piece of work the application does later. An event is the form each message is sent in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_what() -> Sentence<'static> {
    Sentence::plain("queue.explained.unreadable.what", "A delivery is no event its queue could read a message of.")
}

/// A queue holds messages, each a piece of work the application does later. A try is one time its work is begun.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_means() -> Sentence<'static> {
    Sentence::plain("queue.explained.unreadable.means", "Its work is not done, and it is set aside, as no try would read it.")
}

/// A queue holds messages, each a piece of work the application does later. `CloudEvents` is a standard for events.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_todo() -> Sentence<'static> {
    Sentence::plain("queue.explained.unreadable.todo", "Send each message as an event of CloudEvents 1.0 whose data is the message as JSON.")
}

/// A queue holds messages, each a piece of work the application does later.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("queue.explained.refused.what", "The queue refused the message.")
}

/// A queue holds messages, each a piece of work the application does later.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("queue.explained.refused.todo", "Send a message the queue takes, as the detail says.")
}

/// A queue holds messages, each a piece of work the application does later.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unavailable_what() -> Sentence<'static> {
    Sentence::plain("queue.explained.unavailable.what", "The queue could not be reached.")
}

/// A queue holds messages, each a piece of work the application does later. An id is a text by which one is known.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unavailable_todo() -> Sentence<'static> {
    Sentence::plain("queue.explained.unavailable.todo", "Try again later; a message sent again under its id is sent once.")
}

/// A queue holds messages, each a piece of work the application does later. A consumer is the part of the application that does the work of one queue.
#[cfg(feature = "problem")]
pub(crate) const fn explained_doubled_what() -> Sentence<'static> {
    Sentence::plain("queue.explained.doubled.what", "A queue was given a second consumer.")
}

/// A queue holds messages, each a piece of work the application does later. A consumer is the part of the application that does the work of one queue.
#[cfg(feature = "problem")]
pub(crate) const fn explained_doubled_todo() -> Sentence<'static> {
    Sentence::plain("queue.explained.doubled.todo", "Add one consumer for each queue.")
}

/// A queue holds messages, each a piece of work the application does later. A consumer is the part of the application that does the work of one queue.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unconsumed_what() -> Sentence<'static> {
    Sentence::plain("queue.explained.unconsumed.what", "A message came from a queue the application consumes none of.")
}

/// A queue holds messages, each a piece of work the application does later. A consumer is the part of the application that does the work of one queue.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unconsumed_means() -> Sentence<'static> {
    Sentence::plain("queue.explained.unconsumed.means", "It is left for the version of the application that consumes it.")
}

/// A queue holds messages, each a piece of work the application does later. A consumer is the part of the application that does the work of one queue.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unconsumed_todo() -> Sentence<'static> {
    Sentence::plain("queue.explained.unconsumed.todo", "Add a consumer for the queue, or send it nothing.")
}

/// A queue holds messages, each a piece of work the application does later. To claim a message is to keep it from others while its work is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_visibility_what() -> Sentence<'static> {
    Sentence::plain("queue.explained.no_visibility.what", "A queue would claim its messages for no time.")
}

/// A queue holds messages, each a piece of work the application does later. To claim a message is to keep it from others while its work is done.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_visibility_todo() -> Sentence<'static> {
    Sentence::plain("queue.explained.no_visibility.todo", "Claim each message for at least a millisecond.")
}

/// A queue holds messages, each a piece of work the application does later. A consumer is the part of the application that does the work of one queue.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unproven_what() -> Sentence<'static> {
    Sentence::plain("queue.explained.unproven.what", "A queue's store does not promise that a message is one consumer's.")
}

/// A queue holds messages, each a piece of work the application does later. `KvQueue::shared` is a name in the application's code.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unproven_todo() -> Sentence<'static> {
    Sentence::plain("queue.explained.unproven.todo", "Keep the queue in another store, or make it with `KvQueue::shared` where a message's work may be done twice at once.")
}

/// A queue holds messages, each a piece of work the application does later. An id is a text by which a message is known.
#[cfg(feature = "problem")]
pub(crate) const fn explained_misnamed_what() -> Sentence<'static> {
    Sentence::plain("queue.explained.misnamed.what", "A queue's name or a message's id is not one.")
}

/// A queue holds messages, each a piece of work the application does later. An id is a text by which a message is known, and ASCII the plain letters, digits and signs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_misnamed_todo() -> Sentence<'static> {
    Sentence::plain("queue.explained.misnamed.todo", "Name each queue in lower-case letters, digits and `-`, and each id in ASCII.")
}

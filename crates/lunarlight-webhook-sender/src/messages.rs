//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go. The network is the one the application runs in.
pub(crate) const fn unheld_inward() -> Message<'static> {
    Message::plain("webhook_sender.unheld.inward", "the client's policy lets a webhook lead into the network")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go. The names are those of hosts.
pub(crate) const fn unheld_unchecked() -> Message<'static> {
    Message::plain("webhook_sender.unheld.unchecked", "the client leaves names unchecked that it could look up")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go.
pub(crate) const fn unheld_following() -> Message<'static> {
    Message::plain("webhook_sender.unheld.following", "the client's policy follows redirects")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go.
pub(crate) const fn unheld_untimed() -> Message<'static> {
    Message::plain("webhook_sender.unheld.untimed", "the client's policy gives an answer no total time")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The tables are those of a database the application keeps them in. The reason is a message of its own.
pub(crate) fn run_store(reason: &dyn Says) -> Message<'_> {
    let english = format!("the webhooks' tables: {reason}");
    Message::new("webhook_sender.run.store", english)
        .public("reason", reason.said())
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The reason is what the application said of them, a message of its own.
pub(crate) fn run_subscribers(reason: &dyn Says) -> Message<'_> {
    let english = format!("the webhooks' subscribers: {reason}");
    Message::new("webhook_sender.run.subscribers", english)
        .public("reason", reason.said())
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. An event is what happened, and its id is a text the application gave it.
pub(crate) const fn unsignable() -> Message<'static> {
    Message::plain("webhook_sender.unsignable", "the id of a webhook's event holds a full stop, which none that is signed may")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unheld_what() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.unheld.what", "The webhooks have no client they may be sent through.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unheld_means() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.unheld.means", "The application does not run as it was written.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unheld_inward() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.unheld.inward", "Send webhooks under a policy that lets a request lead out alone.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go. `Policy::STANDARD` is a name in the code, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unheld_unchecked() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.unheld.unchecked", "Hold the client to `Policy::STANDARD`, which checks where each name leads.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unheld_following() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.unheld.following", "Send webhooks under a policy that follows no redirect.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The client is the part of the application that sends it, and its policy says where a request may go.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unheld_untimed() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.unheld.untimed", "Send webhooks under a policy that gives an answer a total time.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsignable_what() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.unsignable.what", "An event cannot be sent as a webhook.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsignable_means() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.unsignable.means", "Nothing of it was written.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. An event is what happened, and its id is a text the application gave it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsignable_todo() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.unsignable.todo", "Give the event an id without a full stop.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. The tables are those of a database the application keeps them in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_run_store() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.run.store", "The webhooks' tables could not be used.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber.
#[cfg(feature = "problem")]
pub(crate) const fn explained_run_subscribers() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.run.subscribers", "The webhooks' subscribers could not be told of.")
}

/// A webhook is a request the application sends to the address of whoever wants to know what happens in it, a subscriber. Its id is that of what happened, the same each time it is sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_run_means() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.run.means", "What was not written down is sent again, under its id.")
}

/// The detail is a sentence that is shown beside this one. A run is one time that the webhooks that wait are sent.
#[cfg(feature = "problem")]
pub(crate) const fn explained_run_todo() -> Sentence<'static> {
    Sentence::plain("webhook_sender.explained.run.todo", "Mend what the detail says; the next run goes on from there.")
}

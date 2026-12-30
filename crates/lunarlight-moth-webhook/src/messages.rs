//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::Sentence;

/// What the request asked for did not happen.
pub(crate) const fn undone() -> Sentence<'static> {
    Sentence::plain("moth_webhook.undone", "The request was not acted on.")
}

/// A webhook is where another service delivers its events, each signed.
pub(crate) const fn refused_unverified() -> Sentence<'static> {
    Sentence::plain("moth_webhook.refused.unverified", "the request is not a delivery the route's webhook verifies")
}

/// A webhook is where another service, the vendor, delivers its events, each signed.
pub(crate) const fn explained_unverified_what() -> Sentence<'static> {
    Sentence::plain("moth_webhook.explained.unverified.what", "A webhook delivery was refused.")
}

/// A webhook is where another service, the vendor, delivers its events, each signed.
pub(crate) const fn explained_unverified_todo() -> Sentence<'static> {
    Sentence::plain("moth_webhook.explained.unverified.todo", "If the vendor sent it, have whoever runs the application check the webhook's keys and its store of deliveries.")
}

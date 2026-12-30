//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Lasting, Message, Whole};

/// A timeout of no time was asked for, and nothing is reached in no time.
pub(crate) const fn no_timeout() -> Message<'static> {
    Message::plain("clock.no_timeout", "a timeout is more than no time")
}

/// The timeout was held to a ceiling, a whole number of milliseconds, as a service writes one. It was no time or longer than the ceiling.
pub(crate) fn no_timeout_millis(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a timeout is more than no time and at most {most} ms");
    Message::new("clock.no_timeout_millis", english)
        .public("most", most)
}

/// The timeout was held to a ceiling that is no whole number of milliseconds. It was no time or longer than the ceiling.
pub(crate) fn no_timeout_lasting(most: Lasting) -> Message<'static> {
    let english = format!("a timeout is more than no time and at most {most}");
    Message::new("clock.no_timeout_lasting", english)
        .public("most", most)
}

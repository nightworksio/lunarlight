//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;

/// Said on the door.
///
/// `acme.plain.closed`
pub(crate) const fn plain_closed() -> Message<'static> {
    Message::plain("acme.plain.closed", "it's {closed}: \"until\" `eight` ${soon} \\")
}

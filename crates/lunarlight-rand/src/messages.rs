//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;

/// Random bytes are what a secret is made of, so that nobody can guess it. The reason is what the host said, in English.
///
/// `rand.unavailable`
pub(crate) fn unavailable(reason: &str) -> Message<'_> {
    let english = format!("the host gave no random bytes: {reason}");
    Message::new("rand.unavailable", english)
        .private("reason", reason)
}

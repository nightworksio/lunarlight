//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::Message;

/// Random bytes are what a secret is made of, so that nobody can guess it. The reason is what the host said, in English.
pub(crate) fn unavailable(reason: &str) -> Message<'_> {
    let english = format!("the host gave no random bytes: {reason}");
    Message::new("rand.unavailable", english)
        .private("reason", reason)
}

/// Random bytes are what a secret is made of. Whatever gives them had some or none, and not as many as were needed, so none were used.
pub(crate) const fn too_few() -> Message<'static> {
    Message::plain("rand.too_few", "the source gave fewer random bytes than were asked for")
}

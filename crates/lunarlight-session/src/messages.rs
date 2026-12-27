//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The browser says so of a request that would change something.
pub(crate) const fn refused_cross_origin() -> Message<'static> {
    Message::plain("session.refused.cross_origin", "the request was sent by another site's page")
}

/// A form token is a text the application puts in its own forms, which another site cannot know.
pub(crate) const fn refused_form_token() -> Message<'static> {
    Message::plain("session.refused.form_token", "the request does not carry its session's form token")
}

/// What is in backquotes is written so in the key and stays as it is.
pub(crate) const fn unmade_bad_key() -> Message<'static> {
    Message::plain("session.unmade.bad_key", "a kept key is not `sha256:` and 64 lowercase hex digits")
}

/// An origin is the address of a site: its scheme, host and port.
pub(crate) const fn unmade_bad_origin() -> Message<'static> {
    Message::plain("session.unmade.bad_origin", "an origin is no URL of https or http with a host")
}

/// A session's id is made of random bytes, so that nobody can guess it.
pub(crate) const fn unmade_unrandom() -> Message<'static> {
    Message::plain("session.unmade.unrandom", "no random bytes could be drawn")
}

/// The reason is a message of its own, which says why the source of the random bytes gave none.
pub(crate) fn because_unrandom(reason: &dyn Says) -> Message<'_> {
    let english = format!("no random bytes could be drawn: {reason}");
    Message::new("session.because.unrandom", english)
        .private("reason", reason.said())
}

/// It follows what happened to the request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused() -> Sentence<'static> {
    Sentence::plain("session.explained.refused", "Nothing the request asked for was done.")
}

/// It follows what was wrong with what the application itself gave.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmade() -> Sentence<'static> {
    Sentence::plain("session.explained.unmade", "No session was begun, found or checked.")
}

/// The request would change something, and came from a page that is not the application's.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cross_origin_what() -> Sentence<'static> {
    Sentence::plain("session.explained.cross_origin.what", "Another site's page sent the request.")
}

/// It is said to the person whose browser sent the request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cross_origin_todo() -> Sentence<'static> {
    Sentence::plain("session.explained.cross_origin.todo", "Send it again from the application's own page.")
}

/// The token is a text the application puts in its own forms, which another site cannot know.
#[cfg(feature = "problem")]
pub(crate) const fn explained_form_token_what() -> Sentence<'static> {
    Sentence::plain("session.explained.form_token.what", "The request does not carry its form's token.")
}

/// It is said to the person whose browser sent the form.
#[cfg(feature = "problem")]
pub(crate) const fn explained_form_token_todo() -> Sentence<'static> {
    Sentence::plain("session.explained.form_token.todo", "Reload the page and send the form again.")
}

/// The key is what the application's store keeps the session under.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_key_what() -> Sentence<'static> {
    Sentence::plain("session.explained.bad_key.what", "A session's kept key is not written as one.")
}

/// What is in backquotes is written so in the key and stays as it is; SHA-256 is the name of a hash.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_key_todo() -> Sentence<'static> {
    Sentence::plain("session.explained.bad_key.todo", "Keep it as `sha256:` and the 64 lowercase hex digits of the id's SHA-256.")
}

/// An origin is the address of a site: its scheme, host and port.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_origin_what() -> Sentence<'static> {
    Sentence::plain("session.explained.bad_origin.what", "An origin the application names as its own is not one.")
}

/// What is in backquotes is an example of an origin and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_origin_todo() -> Sentence<'static> {
    Sentence::plain("session.explained.bad_origin.todo", "Name each origin as a browser does, such as `https://notes.example`.")
}

/// A session's id is made of random bytes, so that nobody can guess it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_what() -> Sentence<'static> {
    Sentence::plain("session.explained.unrandom.what", "No random bytes could be drawn.")
}

/// The host is the machine or the platform the application runs on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_todo() -> Sentence<'static> {
    Sentence::plain("session.explained.unrandom.todo", "Check that the host has a source of random bytes; no id is made from a weaker one.")
}

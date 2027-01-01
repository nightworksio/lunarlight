//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::Message;
#[cfg(any(feature = "oauth", feature = "problem"))]
use lunarlight_said::Sentence;

/// The token is a text a program sends to show that it may use an API.
#[cfg(feature = "oauth")]
pub(crate) const fn access_absent() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.absent", "the request carries no access token")
}

/// The credentials are the line of the request the token is sent in.
#[cfg(feature = "oauth")]
pub(crate) const fn access_unread() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.unread", "the request's credentials cannot be read")
}

/// A scope is a part of an API a token is good for.
#[cfg(feature = "oauth")]
pub(crate) const fn access_scope() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.scope", "the access token lacks a scope the route needs")
}

/// Whoever issued the token could not be asked about it.
#[cfg(feature = "oauth")]
pub(crate) const fn access_unchecked() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.unchecked", "the access token could not be checked")
}

/// The token is a text a program sends to show that it may use an API.
#[cfg(feature = "oauth")]
pub(crate) const fn access_refused() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.refused", "the access token is not accepted")
}

/// What the request asked for did not happen.
#[cfg(feature = "oauth")]
pub(crate) const fn access_undone() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.undone", "Nothing was done.")
}

/// The token is a text a program sends to show that it may use an API.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_absent_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.absent.what", "The request needs an access token.")
}

/// The challenge is a part of the answer that names the server that issues the tokens; a bearer token is one that is good for whoever holds it.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_absent_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.absent.todo", "Ask the authorization server the challenge leads to for one, and send it as a bearer token.")
}

/// The credentials are the line of the request the token is sent in.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_unread_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unread.what", "The request's credentials cannot be read.")
}

/// What is in backquotes is written in the request and stays as it is.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unread.todo", "Send one `Authorization` field, of the word `Bearer` and one access token.")
}

/// A scope is a part of an API a token is good for, and this request asks for another.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_scope_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.scope.what", "The access token does not reach this far.")
}

/// The challenge is a part of the answer that names the scopes.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_scope_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.scope.todo", "Ask for a token with the scopes the challenge names.")
}

/// Whoever issued the token could not be asked about it.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_unchecked_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unchecked.what", "The access token could not be checked.")
}

/// The fault is not that of whoever sent the request.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_unchecked_means() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unchecked.means", "Nothing was done, and the token may be good.")
}

/// The same request is likely to work.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_unchecked_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unchecked.todo", "Send the request again later.")
}

/// The token is a text a program sends to show that it may use an API.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_refused_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.refused.what", "The access token is not accepted.")
}

/// The authorization server is the one that issues the tokens.
#[cfg(feature = "oauth")]
pub(crate) const fn access_explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.refused.todo", "Ask the authorization server for another one, for this API.")
}

/// To admit a credential is to take it as a proof of who sends a request. A bearer token is a text that serves whoever holds it.
pub(crate) const fn admit_bearers() -> Message<'static> {
    Message::plain("moth_auth.admit.bearers", "the application admits bearer tokens already")
}

/// To admit a credential is to take it as a proof of who sends a request. A session is what a browser holds once somebody signed in.
pub(crate) const fn admit_sessions() -> Message<'static> {
    Message::plain("moth_auth.admit.sessions", "the application admits sessions already")
}

/// To admit a credential is to take it as a proof of who sends a request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_admit_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.explained.admit.what", "The application is told twice how to admit one kind of credential.")
}

/// To admit a credential is to take it as a proof of who sends a request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_admit_means() -> Sentence<'static> {
    Sentence::plain("moth_auth.explained.admit.means", "The second way is refused, as it would undo what the first one holds a credential to.")
}

/// The names between backticks are of calls in the application's code, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_admit_bearers_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.explained.admit.bearers_todo", "Keep one call, of `bearers` or of `bearers_outliving_resets`.")
}

/// The names between backticks are of calls in the application's code, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_admit_sessions_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.explained.admit.sessions_todo", "Keep one call, of `sessions` or of `irrevocable_sessions`.")
}

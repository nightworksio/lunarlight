//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Sentence;

/// The token is a text a program sends to show that it may use an API.
pub(crate) const fn access_absent() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.absent", "the request carries no access token")
}

/// The credentials are the line of the request the token is sent in.
pub(crate) const fn access_unread() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.unread", "the request's credentials cannot be read")
}

/// A scope is a part of an API a token is good for.
pub(crate) const fn access_scope() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.scope", "the access token lacks a scope the route needs")
}

/// Whoever issued the token could not be asked about it.
pub(crate) const fn access_unchecked() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.unchecked", "the access token could not be checked")
}

/// The token is a text a program sends to show that it may use an API.
pub(crate) const fn access_refused() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.refused", "the access token is not accepted")
}

/// What the request asked for did not happen.
pub(crate) const fn access_undone() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.undone", "Nothing was done.")
}

/// The token is a text a program sends to show that it may use an API.
pub(crate) const fn access_explained_absent_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.absent.what", "The request needs an access token.")
}

/// The challenge is a part of the answer that names the server that issues the tokens; a bearer token is one that is good for whoever holds it.
pub(crate) const fn access_explained_absent_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.absent.todo", "Ask the authorization server the challenge leads to for one, and send it as a bearer token.")
}

/// The credentials are the line of the request the token is sent in.
pub(crate) const fn access_explained_unread_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unread.what", "The request's credentials cannot be read.")
}

/// What is in backquotes is written in the request and stays as it is.
pub(crate) const fn access_explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unread.todo", "Send one `Authorization` field, of the word `Bearer` and one access token.")
}

/// A scope is a part of an API a token is good for, and this request asks for another.
pub(crate) const fn access_explained_scope_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.scope.what", "The access token does not reach this far.")
}

/// The challenge is a part of the answer that names the scopes.
pub(crate) const fn access_explained_scope_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.scope.todo", "Ask for a token with the scopes the challenge names.")
}

/// Whoever issued the token could not be asked about it.
pub(crate) const fn access_explained_unchecked_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unchecked.what", "The access token could not be checked.")
}

/// The fault is not that of whoever sent the request.
pub(crate) const fn access_explained_unchecked_means() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unchecked.means", "Nothing was done, and the token may be good.")
}

/// The same request is likely to work.
pub(crate) const fn access_explained_unchecked_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.unchecked.todo", "Send the request again later.")
}

/// The token is a text a program sends to show that it may use an API.
pub(crate) const fn access_explained_refused_what() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.refused.what", "The access token is not accepted.")
}

/// The authorization server is the one that issues the tokens.
pub(crate) const fn access_explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("moth_auth.access.explained.refused.todo", "Ask the authorization server for another one, for this API.")
}

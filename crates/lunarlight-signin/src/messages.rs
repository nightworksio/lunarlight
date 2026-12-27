//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Sentence;

/// What the request asked for did not happen.
///
/// `signin.undone`
pub(crate) const fn undone() -> Sentence<'static> {
    Sentence::plain("signin.undone", "The request was not acted on.")
}

/// The person tried to sign in, or has no session.
///
/// `signin.signed_out`
pub(crate) const fn signed_out() -> Sentence<'static> {
    Sentence::plain("signin.signed_out", "The person is not signed in.")
}

/// What the request asked for did not happen, and sending it again does not help.
///
/// `signin.faulted`
pub(crate) const fn faulted() -> Sentence<'static> {
    Sentence::plain("signin.faulted", "The request was not acted on: the fault is the application's.")
}

/// A bearer token is a text a program sends to show that it may use an API. Authorization is the name of a header, and stays as it is.
///
/// `signin.refused.no_bearer`
pub(crate) const fn refused_no_bearer() -> Sentence<'static> {
    Sentence::plain("signin.refused.no_bearer", "the request carries no bearer token")
}

/// The credentials are the line of the request a token or a key is sent in. Authorization and Bearer are written in it, and stay as they are.
///
/// `signin.refused.unread_authorization`
pub(crate) const fn refused_unread_authorization() -> Sentence<'static> {
    Sentence::plain("signin.refused.unread_authorization", "the request's credentials cannot be read")
}

/// A bearer token is a text a program sends to show that it may use an API.
///
/// `signin.refused.bearer`
pub(crate) const fn refused_bearer() -> Sentence<'static> {
    Sentence::plain("signin.refused.bearer", "the request's bearer token is not one the application takes")
}

/// A person can end every session they have, and a token made before that opens nothing.
///
/// `signin.refused.bearer_ended`
pub(crate) const fn refused_bearer_ended() -> Sentence<'static> {
    Sentence::plain("signin.refused.bearer_ended", "the request's bearer token is of before its subject's sessions were ended")
}

/// A session is what keeps a person signed in to a web application.
///
/// `signin.refused.no_session`
pub(crate) const fn refused_no_session() -> Sentence<'static> {
    Sentence::plain("signin.refused.no_session", "the request carries no session the application holds")
}

/// A session is what keeps a person signed in to a web application.
///
/// `signin.refused.session_idle`
pub(crate) const fn refused_session_idle() -> Sentence<'static> {
    Sentence::plain("signin.refused.session_idle", "the session was left unused for longer than it is kept")
}

/// A session is what keeps a person signed in to a web application.
///
/// `signin.refused.session_expired`
pub(crate) const fn refused_session_expired() -> Sentence<'static> {
    Sentence::plain("signin.refused.session_expired", "the session is older than it is kept")
}

/// A site is a web site; another one sent the request in the name of the person.
///
/// `signin.refused.cross_origin`
pub(crate) const fn refused_cross_origin() -> Sentence<'static> {
    Sentence::plain("signin.refused.cross_origin", "the request was sent from another site")
}

/// The token is a hidden part of a form that shows the application itself wrote it.
///
/// `signin.refused.csrf_token`
pub(crate) const fn refused_csrf_token() -> Sentence<'static> {
    Sentence::plain("signin.refused.csrf_token", "the request carries no token of its session's form")
}

/// A sign-in is begun in the browser and finished after the person comes back to it from somewhere else.
///
/// `signin.refused.no_flow`
pub(crate) const fn refused_no_flow() -> Sentence<'static> {
    Sentence::plain("signin.refused.no_flow", "no sign-in was begun in this browser that this answers")
}

/// A sign-in is begun in the browser and finished after the person comes back to it from somewhere else.
///
/// `signin.refused.flow_expired`
pub(crate) const fn refused_flow_expired() -> Sentence<'static> {
    Sentence::plain("signin.refused.flow_expired", "the sign-in this answers was begun too long ago")
}

/// The state is a random text the browser is sent to the provider with and has to bring back.
///
/// `signin.refused.other_state`
pub(crate) const fn refused_other_state() -> Sentence<'static> {
    Sentence::plain("signin.refused.other_state", "the browser came back with another state than it was sent with")
}

/// A provider is another service a person signs in with.
///
/// `signin.refused.denied`
pub(crate) const fn refused_denied() -> Sentence<'static> {
    Sentence::plain("signin.refused.denied", "the provider would not sign the person in")
}

/// A provider is another service a person signs in with.
///
/// `signin.refused.unreachable`
pub(crate) const fn refused_unreachable() -> Sentence<'static> {
    Sentence::plain("signin.refused.unreachable", "nothing answered at the provider")
}

/// An ID token is how a provider, another service, says who a person is.
///
/// `signin.refused.no_id_token`
pub(crate) const fn refused_no_id_token() -> Sentence<'static> {
    Sentence::plain("signin.refused.no_id_token", "the provider answered with no ID token")
}

/// The address is an email address. It is not said which of the two is wrong.
///
/// `signin.refused.credentials`
pub(crate) const fn refused_credentials() -> Sentence<'static> {
    Sentence::plain("signin.refused.credentials", "the address and the password sign nobody in")
}

/// The code is of an authenticator app, asked for after the password.
///
/// `signin.refused.second_factor`
pub(crate) const fn refused_second_factor() -> Sentence<'static> {
    Sentence::plain("signin.refused.second_factor", "the code given does not hold for the account")
}

/// A second factor is an authenticator app whose code is asked for after the password.
///
/// `signin.refused.no_second_factor`
pub(crate) const fn refused_no_second_factor() -> Sentence<'static> {
    Sentence::plain("signin.refused.no_second_factor", "the account has no second factor that this asks about")
}

/// What changes how an account is signed in to asks the person to sign in once more.
///
/// `signin.refused.not_fresh`
pub(crate) const fn refused_not_fresh() -> Sentence<'static> {
    Sentence::plain("signin.refused.not_fresh", "the person signed in too long ago for what the request changes")
}

/// An address or an account is let ask a number of times only.
///
/// `signin.refused.throttled`
pub(crate) const fn refused_throttled() -> Sentence<'static> {
    Sentence::plain("signin.refused.throttled", "more was asked of one address or account than its limit holds")
}

/// The address is an email address, and a link sent to it shows that it is the person's.
///
/// `signin.refused.unverified`
pub(crate) const fn refused_unverified() -> Sentence<'static> {
    Sentence::plain("signin.refused.unverified", "the account's address is not verified")
}

/// The person chose a password for their account.
///
/// `signin.refused.password_short`
pub(crate) const fn refused_password_short() -> Sentence<'static> {
    Sentence::plain("signin.refused.password_short", "the password chosen is shorter than a password is here")
}

/// The person chose a password for their account.
///
/// `signin.refused.password_long`
pub(crate) const fn refused_password_long() -> Sentence<'static> {
    Sentence::plain("signin.refused.password_long", "the password chosen is longer than a password is here")
}

/// The address is an email address.
///
/// `signin.refused.address`
pub(crate) const fn refused_address() -> Sentence<'static> {
    Sentence::plain("signin.refused.address", "the address is empty, or longer than an address is")
}

/// The token is a part of the address of a link the person was mailed.
///
/// `signin.refused.no_token`
pub(crate) const fn refused_no_token() -> Sentence<'static> {
    Sentence::plain("signin.refused.no_token", "the link's token names nothing that is kept")
}

/// The token is a part of the address of a link the person was mailed.
///
/// `signin.refused.token_expired`
pub(crate) const fn refused_token_expired() -> Sentence<'static> {
    Sentence::plain("signin.refused.token_expired", "the link's token was made longer ago than it lasts")
}

/// The link signs a person in, and was mailed to them.
///
/// `signin.refused.link`
pub(crate) const fn refused_link() -> Sentence<'static> {
    Sentence::plain("signin.refused.link", "the link can no longer be used")
}

/// The accounts are what the application keeps of the people who sign in.
///
/// `signin.refused.accounts`
pub(crate) const fn refused_accounts() -> Sentence<'static> {
    Sentence::plain("signin.refused.accounts", "the application's accounts did not answer")
}

/// The person is signed in, and lacks the right.
///
/// `signin.refused.forbidden`
pub(crate) const fn refused_forbidden() -> Sentence<'static> {
    Sentence::plain("signin.refused.forbidden", "the request asks for what its sender may not do")
}

/// The address is the one of the page or the thing the request asks for.
///
/// `signin.refused.not_found`
pub(crate) const fn refused_not_found() -> Sentence<'static> {
    Sentence::plain("signin.refused.not_found", "what the request asks for is not there")
}

/// The store is a database the application keeps sessions in.
///
/// `signin.refused.store`
pub(crate) const fn refused_store() -> Sentence<'static> {
    Sentence::plain("signin.refused.store", "the store the application keeps sign-ins in did not answer")
}

/// The host is the machine or the platform the application runs on.
///
/// `signin.refused.unrandom`
pub(crate) const fn refused_unrandom() -> Sentence<'static> {
    Sentence::plain("signin.refused.unrandom", "the host gave no random bytes")
}

/// An access key is a secret text a person makes for a program that acts for them.
///
/// `signin.refused.access_key`
#[cfg(feature = "access-key")]
pub(crate) const fn refused_access_key() -> Sentence<'static> {
    Sentence::plain("signin.refused.access_key", "the request's access key is not one the application takes")
}

/// An access key is a secret text a person makes for a program that acts for them; a scope is a part of what it may do.
///
/// `signin.refused.access_key_unmade`
#[cfg(feature = "access-key")]
pub(crate) const fn refused_access_key_unmade() -> Sentence<'static> {
    Sentence::plain("signin.refused.access_key_unmade", "the access key is not made as it was asked for")
}

/// A scope is a part of what a key or a token may do; the challenge is a part of the answer that names the scopes.
///
/// `signin.refused.insufficient_scope`
#[cfg(feature = "access-key")]
pub(crate) const fn refused_insufficient_scope() -> Sentence<'static> {
    Sentence::plain("signin.refused.insufficient_scope", "the request's credential lacks a scope that is asked for")
}

/// The browser was sent to a provider to sign in and came back.
///
/// `signin.refused.callback`
#[cfg(feature = "oauth")]
pub(crate) const fn refused_callback() -> Sentence<'static> {
    Sentence::plain("signin.refused.callback", "the browser came back without an answer that can be read")
}

/// A provider is another service a person signs in with; a token is its answer.
///
/// `signin.refused.exchange`
#[cfg(feature = "oauth")]
pub(crate) const fn refused_exchange() -> Sentence<'static> {
    Sentence::plain("signin.refused.exchange", "the provider answered with no token")
}

/// A provider is another service a person signs in with; its keys check that an answer is its own.
///
/// `signin.refused.provider_keys`
#[cfg(feature = "oauth")]
pub(crate) const fn refused_provider_keys() -> Sentence<'static> {
    Sentence::plain("signin.refused.provider_keys", "the provider's keys could not be read")
}

/// An ID token is how a provider, another service, says who a person is.
///
/// `signin.refused.id_token`
#[cfg(feature = "oauth")]
pub(crate) const fn refused_id_token() -> Sentence<'static> {
    Sentence::plain("signin.refused.id_token", "the provider's ID token is not one the application takes")
}

/// A passkey is a key on a phone or a computer that signs a person in without a password.
///
/// `signin.refused.passkey`
#[cfg(feature = "passkey")]
pub(crate) const fn refused_passkey() -> Sentence<'static> {
    Sentence::plain("signin.refused.passkey", "the passkey's answer does not hold")
}

/// A bearer token is a text a program sends to show that it may use an API. Authorization is the name of a header, and stays as it is.
///
/// `signin.explained.no_bearer.what`
pub(crate) const fn explained_no_bearer_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_bearer.what", "The request carries no bearer token.")
}

/// A bearer token is a text a program sends to show that it may use an API. Authorization is the name of a header, and stays as it is.
///
/// `signin.explained.no_bearer.todo`
pub(crate) const fn explained_no_bearer_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_bearer.todo", "Send the request with a bearer token in its Authorization.")
}

/// The credentials are the line of the request a token or a key is sent in. Authorization and Bearer are written in it, and stay as they are.
///
/// `signin.explained.unread_authorization.what`
pub(crate) const fn explained_unread_authorization_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.unread_authorization.what", "The request's credentials cannot be read.")
}

/// The credentials are the line of the request a token or a key is sent in. Authorization and Bearer are written in it, and stay as they are.
///
/// `signin.explained.unread_authorization.todo`
pub(crate) const fn explained_unread_authorization_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.unread_authorization.todo", "Send one Authorization, of the word Bearer and one credential.")
}

/// A bearer token is a text a program sends to show that it may use an API.
///
/// `signin.explained.bearer.what`
pub(crate) const fn explained_bearer_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.bearer.what", "The request's bearer token was refused.")
}

/// A bearer token is a text a program sends to show that it may use an API.
///
/// `signin.explained.bearer.todo`
pub(crate) const fn explained_bearer_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.bearer.todo", "Send the request with an unexpired token the application issued for it.")
}

/// A session is what keeps a person signed in to a web application.
///
/// `signin.explained.no_session.what`
pub(crate) const fn explained_no_session_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_session.what", "The request carries no session.")
}

/// A session is what keeps a person signed in to a web application.
///
/// `signin.explained.no_session.todo`
pub(crate) const fn explained_no_session_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_session.todo", "Sign in, and send the request again.")
}

/// A session is what keeps a person signed in to a web application.
///
/// `signin.explained.session_idle.what`
pub(crate) const fn explained_session_idle_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.session_idle.what", "The session was left unused for too long.")
}

/// A session is what keeps a person signed in to a web application.
///
/// `signin.explained.session_idle.todo`
pub(crate) const fn explained_session_idle_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.session_idle.todo", "Sign in again, and send the request again.")
}

/// A session is what keeps a person signed in to a web application.
///
/// `signin.explained.session_expired.what`
pub(crate) const fn explained_session_expired_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.session_expired.what", "The session is older than it is kept.")
}

/// A site is a web site; another one sent the request in the name of the person.
///
/// `signin.explained.cross_origin.what`
pub(crate) const fn explained_cross_origin_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.cross_origin.what", "The request was sent from another site.")
}

/// A site is a web site; another one sent the request in the name of the person.
///
/// `signin.explained.cross_origin.todo`
pub(crate) const fn explained_cross_origin_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.cross_origin.todo", "Send the request from the application's own pages.")
}

/// The token is a hidden part of a form that shows the application itself wrote it.
///
/// `signin.explained.csrf_token.what`
pub(crate) const fn explained_csrf_token_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.csrf_token.what", "The request lacks its form's token.")
}

/// The token is a hidden part of a form that shows the application itself wrote it.
///
/// `signin.explained.csrf_token.todo`
pub(crate) const fn explained_csrf_token_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.csrf_token.todo", "Load the form again, and send it from there.")
}

/// A sign-in is begun in the browser and finished after the person comes back to it from somewhere else.
///
/// `signin.explained.no_flow.what`
pub(crate) const fn explained_no_flow_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_flow.what", "No sign-in was begun in this browser that this answers.")
}

/// A sign-in is begun in the browser and finished after the person comes back to it from somewhere else.
///
/// `signin.explained.no_flow.todo`
pub(crate) const fn explained_no_flow_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_flow.todo", "Begin the sign-in again, in the browser that finishes it.")
}

/// A sign-in is begun in the browser and finished after the person comes back to it from somewhere else.
///
/// `signin.explained.flow_expired.what`
pub(crate) const fn explained_flow_expired_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.flow_expired.what", "The sign-in was begun too long ago.")
}

/// A sign-in is begun in the browser and finished after the person comes back to it from somewhere else.
///
/// `signin.explained.flow_expired.todo`
pub(crate) const fn explained_flow_expired_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.flow_expired.todo", "Begin the sign-in again, and finish it sooner.")
}

/// The state is a random text the browser is sent to the provider with and has to bring back.
///
/// `signin.explained.other_state.what`
pub(crate) const fn explained_other_state_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.other_state.what", "The answer the browser came back with cannot be taken.")
}

/// The state is a random text the browser is sent to the provider with and has to bring back.
///
/// `signin.explained.other_state.todo`
pub(crate) const fn explained_other_state_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.other_state.todo", "Begin the sign-in again.")
}

/// A provider is another service a person signs in with.
///
/// `signin.explained.denied.what`
pub(crate) const fn explained_denied_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.denied.what", "The provider did not sign the person in.")
}

/// A provider is another service a person signs in with.
///
/// `signin.explained.denied.todo`
pub(crate) const fn explained_denied_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.denied.todo", "Begin the sign-in again, and allow it at the provider.")
}

/// A provider is another service a person signs in with.
///
/// `signin.explained.unreachable.what`
pub(crate) const fn explained_unreachable_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.unreachable.what", "The provider gave no answer that signs the person in.")
}

/// A provider is another service a person signs in with.
///
/// `signin.explained.unreachable.todo`
pub(crate) const fn explained_unreachable_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.unreachable.todo", "Try again later; if it goes on, tell whoever runs the application.")
}

/// The address is an email address. It is not said which of the two is wrong.
///
/// `signin.explained.credentials.what`
pub(crate) const fn explained_credentials_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.credentials.what", "The address and the password sign nobody in.")
}

/// The address is an email address. It is not said which of the two is wrong.
///
/// `signin.explained.credentials.todo`
pub(crate) const fn explained_credentials_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.credentials.todo", "Check the address and the password, and sign in again.")
}

/// The code is of an authenticator app, asked for after the password.
///
/// `signin.explained.second_factor.what`
pub(crate) const fn explained_second_factor_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.second_factor.what", "The code was refused.")
}

/// The code is of an authenticator app, asked for after the password.
///
/// `signin.explained.second_factor.todo`
pub(crate) const fn explained_second_factor_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.second_factor.todo", "Wait for the app's next code, and give that one: each is taken once.")
}

/// A second factor is an authenticator app whose code is asked for after the password.
///
/// `signin.explained.no_second_factor.what`
pub(crate) const fn explained_no_second_factor_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_second_factor.what", "The account has no second factor, or none waits for its first code.")
}

/// A second factor is an authenticator app whose code is asked for after the password.
///
/// `signin.explained.no_second_factor.todo`
pub(crate) const fn explained_no_second_factor_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_second_factor.todo", "Enrol an authenticator app, and give its first code within minutes.")
}

/// What changes how an account is signed in to asks the person to sign in once more.
///
/// `signin.explained.not_fresh.what`
pub(crate) const fn explained_not_fresh_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.not_fresh.what", "This changes how the account is signed in to, and the sign-in is not of just now.")
}

/// An address or an account is let ask a number of times only.
///
/// `signin.explained.throttled.what`
pub(crate) const fn explained_throttled_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.throttled.what", "Too much was asked for one address or account.")
}

/// An address or an account is let ask a number of times only.
///
/// `signin.explained.throttled.todo`
pub(crate) const fn explained_throttled_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.throttled.todo", "Wait, and try again.")
}

/// The address is an email address, and a link sent to it shows that it is the person's.
///
/// `signin.explained.unverified.what`
pub(crate) const fn explained_unverified_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.unverified.what", "The account's address is not verified.")
}

/// The address is an email address, and a link sent to it shows that it is the person's.
///
/// `signin.explained.unverified.todo`
pub(crate) const fn explained_unverified_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.unverified.todo", "Follow the link that was sent to the address, and sign in again.")
}

/// The person chose a password for their account.
///
/// `signin.explained.password_short.what`
pub(crate) const fn explained_password_short_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.password_short.what", "The password chosen is too short.")
}

/// The person chose a password for their account.
///
/// `signin.explained.password_short.todo`
pub(crate) const fn explained_password_short_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.password_short.todo", "Choose a longer password.")
}

/// The person chose a password for their account.
///
/// `signin.explained.password_long.what`
pub(crate) const fn explained_password_long_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.password_long.what", "The password chosen is too long.")
}

/// The person chose a password for their account.
///
/// `signin.explained.password_long.todo`
pub(crate) const fn explained_password_long_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.password_long.todo", "Choose a shorter password.")
}

/// The address is an email address.
///
/// `signin.explained.address.what`
pub(crate) const fn explained_address_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.address.what", "The address is empty or too long.")
}

/// The address is an email address.
///
/// `signin.explained.address.todo`
pub(crate) const fn explained_address_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.address.todo", "Send the request with an address.")
}

/// The token is a part of the address of a link the person was mailed.
///
/// `signin.explained.no_token.what`
pub(crate) const fn explained_no_token_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_token.what", "The link's token opens nothing.")
}

/// The token is a part of the address of a link the person was mailed.
///
/// `signin.explained.no_token.todo`
pub(crate) const fn explained_no_token_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.no_token.todo", "Ask for a new link, and follow that one.")
}

/// The token is a part of the address of a link the person was mailed.
///
/// `signin.explained.token_expired.what`
pub(crate) const fn explained_token_expired_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.token_expired.what", "The link was made too long ago.")
}

/// The token is a part of the address of a link the person was mailed.
///
/// `signin.explained.token_expired.todo`
pub(crate) const fn explained_token_expired_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.token_expired.todo", "Ask for a new link, and follow it sooner.")
}

/// The link signs a person in, and was mailed to them.
///
/// `signin.explained.link.what`
pub(crate) const fn explained_link_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.link.what", "The link can no longer be used.")
}

/// The link signs a person in, and was mailed to them.
///
/// `signin.explained.link.todo`
pub(crate) const fn explained_link_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.link.todo", "Ask for a new link.")
}

/// The accounts are what the application keeps of the people who sign in.
///
/// `signin.explained.accounts.what`
pub(crate) const fn explained_accounts_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.accounts.what", "The application could not reach its accounts.")
}

/// The accounts are what the application keeps of the people who sign in.
///
/// `signin.explained.accounts.todo`
pub(crate) const fn explained_accounts_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.accounts.todo", "Try again later.")
}

/// The person is signed in, and lacks the right.
///
/// `signin.explained.forbidden.what`
pub(crate) const fn explained_forbidden_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.forbidden.what", "The request asks for something its sender may not do.")
}

/// The person is signed in, and lacks the right.
///
/// `signin.explained.forbidden.todo`
pub(crate) const fn explained_forbidden_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.forbidden.todo", "Ask whoever runs the application for the right to do it.")
}

/// The address is the one of the page or the thing the request asks for.
///
/// `signin.explained.not_found.what`
pub(crate) const fn explained_not_found_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.not_found.what", "What the request asks for is not there.")
}

/// The address is the one of the page or the thing the request asks for.
///
/// `signin.explained.not_found.todo`
pub(crate) const fn explained_not_found_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.not_found.todo", "Check the address, and send the request again.")
}

/// The store is a database the application keeps sessions in.
///
/// `signin.explained.store.what`
pub(crate) const fn explained_store_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.store.what", "The application could not reach the store it keeps sign-ins in.")
}

/// The host is the machine or the platform the application runs on.
///
/// `signin.explained.unrandom.what`
pub(crate) const fn explained_unrandom_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.unrandom.what", "The application could not draw a random value.")
}

/// Whoever runs the application set it up wrongly.
///
/// `signin.explained.setting.what`
pub(crate) const fn explained_setting_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.setting.what", "The application is not set up to answer this.")
}

/// Whoever runs the application set it up wrongly.
///
/// `signin.explained.setting.todo`
pub(crate) const fn explained_setting_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.setting.todo", "Report it to whoever runs the application.")
}

/// An access key is a secret text a person makes for a program that acts for them.
///
/// `signin.explained.access_key.what`
#[cfg(feature = "access-key")]
pub(crate) const fn explained_access_key_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.access_key.what", "The request's access key was refused.")
}

/// An access key is a secret text a person makes for a program that acts for them.
///
/// `signin.explained.access_key.todo`
#[cfg(feature = "access-key")]
pub(crate) const fn explained_access_key_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.access_key.todo", "Send the request with a key that is in its holder's list and whose time is not up.")
}

/// An access key is a secret text a person makes for a program that acts for them; a scope is a part of what it may do.
///
/// `signin.explained.access_key_unmade.what`
#[cfg(feature = "access-key")]
pub(crate) const fn explained_access_key_unmade_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.access_key_unmade.what", "The access key was not made.")
}

/// An access key is a secret text a person makes for a program that acts for them; a scope is a part of what it may do.
///
/// `signin.explained.access_key_unmade.todo`
#[cfg(feature = "access-key")]
pub(crate) const fn explained_access_key_unmade_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.access_key_unmade.todo", "Check its name, how long it lasts, that you have each of its scopes, and how many keys you hold.")
}

/// A scope is a part of what a key or a token may do; the challenge is a part of the answer that names the scopes.
///
/// `signin.explained.insufficient_scope.what`
#[cfg(feature = "access-key")]
pub(crate) const fn explained_insufficient_scope_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.insufficient_scope.what", "The request's key or token does not have a scope this asks for.")
}

/// A scope is a part of what a key or a token may do; the challenge is a part of the answer that names the scopes.
///
/// `signin.explained.insufficient_scope.todo`
#[cfg(feature = "access-key")]
pub(crate) const fn explained_insufficient_scope_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.insufficient_scope.todo", "Send the request with a key or a token that has the scopes the challenge names.")
}

/// An ID token is how a provider, another service, says who a person is.
///
/// `signin.explained.id_token.what`
#[cfg(feature = "oauth")]
pub(crate) const fn explained_id_token_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.id_token.what", "The provider's answer was refused.")
}

/// An ID token is how a provider, another service, says who a person is.
///
/// `signin.explained.id_token.todo`
#[cfg(feature = "oauth")]
pub(crate) const fn explained_id_token_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.id_token.todo", "Begin the sign-in again; if it goes on, tell whoever runs the application.")
}

/// A passkey is a key on a phone or a computer that signs a person in without a password.
///
/// `signin.explained.passkey.what`
#[cfg(feature = "passkey")]
pub(crate) const fn explained_passkey_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.passkey.what", "The passkey's answer was refused.")
}

/// A passkey is a key on a phone or a computer that signs a person in without a password.
///
/// `signin.explained.passkey.todo`
#[cfg(feature = "passkey")]
pub(crate) const fn explained_passkey_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.passkey.todo", "Try again with a passkey registered for this application.")
}

/// The accounts are what the application keeps of the people who sign in. Whoever runs the application reads this.
///
/// `signin.explained.unkept.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.unkept.what", "The application's accounts did not answer.")
}

/// Whoever runs the application reads this.
///
/// `signin.explained.unkept.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_means() -> Sentence<'static> {
    Sentence::plain("signin.explained.unkept.means", "Nobody was signed in, and no account was made or changed.")
}

/// Whoever runs the application reads this.
///
/// `signin.explained.unkept.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkept_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.unkept.todo", "Mend what the accounts are kept in, and send the request again.")
}

/// A notice is a mail about an account. Whoever runs the application reads this.
///
/// `signin.explained.unsent.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent_what() -> Sentence<'static> {
    Sentence::plain("signin.explained.unsent.what", "A notice was not sent to its address.")
}

/// Whoever runs the application reads this.
///
/// `signin.explained.unsent.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent_means() -> Sentence<'static> {
    Sentence::plain("signin.explained.unsent.means", "Whoever it was for has no link to follow, and the answer was the same as if it were sent.")
}

/// Whoever runs the application reads this.
///
/// `signin.explained.unsent.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent_todo() -> Sentence<'static> {
    Sentence::plain("signin.explained.unsent.todo", "Mend what the application sends with, and have the person ask again.")
}

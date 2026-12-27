//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A value is one the program was given, such as a client id.
///
/// `oauth.reason.bad_setting`
pub(crate) const fn reason_bad_setting() -> Message<'static> {
    Message::plain("oauth.reason.bad_setting", "a value given for it cannot be sent as it is")
}

/// A credential is a password, a token or a key.
///
/// `oauth.reason.bad_url`
pub(crate) const fn reason_bad_url() -> Message<'static> {
    Message::plain("oauth.reason.bad_url", "a URL is not one a credential may be sent to")
}

/// The service is the one that gives out the tokens.
///
/// `oauth.reason.refused`
pub(crate) const fn reason_refused() -> Message<'static> {
    Message::plain("oauth.reason.refused", "the service refused")
}

/// The service is the one that gives out the tokens.
///
/// `oauth.reason.busy`
pub(crate) const fn reason_busy() -> Message<'static> {
    Message::plain("oauth.reason.busy", "the service asked to be asked again later")
}

/// The answer is that of the service that was asked.
///
/// `oauth.reason.too_large`
pub(crate) const fn reason_too_large() -> Message<'static> {
    Message::plain("oauth.reason.too_large", "the answer is longer than is read")
}

/// The specification is the standard the answer is held to.
///
/// `oauth.reason.malformed`
pub(crate) const fn reason_malformed() -> Message<'static> {
    Message::plain("oauth.reason.malformed", "the answer is not written as its specification writes it")
}

/// A code is one a person types on another device to sign in there.
///
/// `oauth.reason.tokenless`
pub(crate) const fn reason_tokenless() -> Message<'static> {
    Message::plain("oauth.reason.tokenless", "the answer holds no token or code that can be sent")
}

/// The issuer is the service that gives out the tokens.
///
/// `oauth.reason.wrong_issuer`
pub(crate) const fn reason_wrong_issuer() -> Message<'static> {
    Message::plain("oauth.reason.wrong_issuer", "the answer names another issuer than the one asked")
}

/// The metadata is a document in which an API describes itself.
///
/// `oauth.reason.wrong_resource`
pub(crate) const fn reason_wrong_resource() -> Message<'static> {
    Message::plain("oauth.reason.wrong_resource", "the metadata names another API than the one it was asked for")
}

/// The state is a text the browser is sent with, and has to come back with.
///
/// `oauth.reason.wrong_state`
pub(crate) const fn reason_wrong_state() -> Message<'static> {
    Message::plain("oauth.reason.wrong_state", "the browser came back with another state than it was sent with")
}

/// An assertion is a signed text by which a program shows who it is.
///
/// `oauth.reason.unsigned`
pub(crate) const fn reason_unsigned() -> Message<'static> {
    Message::plain("oauth.reason.unsigned", "the assertion could not be signed")
}

/// A request holds random bytes, so that nobody can guess it.
///
/// `oauth.reason.unrandom`
pub(crate) const fn reason_unrandom() -> Message<'static> {
    Message::plain("oauth.reason.unrandom", "no random bytes could be drawn")
}

/// The request was for the keys of a provider, or about a token.
///
/// `oauth.reason.unanswered`
pub(crate) const fn reason_unanswered() -> Message<'static> {
    Message::plain("oauth.reason.unanswered", "nothing answered the request")
}

/// The provider is the service people sign in at. A token names the key it was signed with.
///
/// `oauth.reason.unknown_key`
pub(crate) const fn reason_unknown_key() -> Message<'static> {
    Message::plain("oauth.reason.unknown_key", "the provider publishes no key the token names")
}

/// The provider is the service people sign in at.
///
/// `oauth.reason.unfit_key`
pub(crate) const fn reason_unfit_key() -> Message<'static> {
    Message::plain("oauth.reason.unfit_key", "the provider publishes no key that fits how the token is signed")
}

/// It follows one of the messages under `reason`, or that with another part after it. The answer was longer than this many bytes.
///
/// `oauth.part.limit`
pub(crate) fn part_limit(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.is_one() {
        format!("{what}, which is {most} byte")
    } else {
        format!("{what}, which is {most} bytes")
    };
    Message::new("oauth.part.limit", english)
        .public("what", what.said())
        .public("most", most)
}

/// It follows one of the messages under `reason`, or that with another part after it. The code is the word the service named its refusal by.
///
/// `oauth.part.code`
pub(crate) fn part_code<'m>(what: &'m dyn Says, code: &'m str) -> Message<'m> {
    let english = format!("{what}: {code}");
    Message::new("oauth.part.code", english)
        .public("what", what.said())
        .private("code", code)
}

/// It follows one of the messages under `reason`, or that with another part after it. The code and the number are those the service named its refusal by.
///
/// `oauth.part.code_and_number`
pub(crate) fn part_code_and_number<'m>(what: &'m dyn Says, code: &'m str, number: impl Into<Whole>) -> Message<'m> {
    let number: Whole = number.into();
    let english = format!("{what}: {code} ({number})");
    Message::new("oauth.part.code_and_number", english)
        .public("what", what.said())
        .private("code", code)
        .public("number", number)
}

/// It follows one of the messages under `reason`, or that with another part after it. The number is the one the service named its refusal by.
///
/// `oauth.part.number`
pub(crate) fn part_number(what: &dyn Says, number: impl Into<Whole>) -> Message<'_> {
    let number: Whole = number.into();
    let english = format!("{what}: {number}");
    Message::new("oauth.part.number", english)
        .public("what", what.said())
        .public("number", number)
}

/// It follows one of the messages under `reason`, or that with another part after it. The status is the number of an HTTP answer, such as 400.
///
/// `oauth.part.status`
pub(crate) fn part_status(what: &dyn Says, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("{what}, status {status}");
    Message::new("oauth.part.status", english)
        .public("what", what.said())
        .public("status", status)
}

/// It follows one of the messages under `reason`, or that with another part after it. The s stands for seconds.
///
/// `oauth.part.wait`
pub(crate) fn part_wait(what: &dyn Says, seconds: impl Into<Whole>) -> Message<'_> {
    let seconds: Whole = seconds.into();
    let english = format!("{what}, for {seconds}s");
    Message::new("oauth.part.wait", english)
        .public("what", what.said())
        .public("seconds", seconds)
}

/// It follows one of the messages under `reason`, or that with another part after it. The reason is a message of its own, which says why nothing was signed.
///
/// `oauth.part.signer`
pub(crate) fn part_signer<'m>(what: &'m dyn Says, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {reason}");
    Message::new("oauth.part.signer", english)
        .public("what", what.said())
        .private("reason", reason.said())
}

/// It follows one of the messages under `reason`, or that with another part after it. The endpoint is the name of a URL in the metadata of a service, such as `jwks_uri`.
///
/// `oauth.part.endpoint`
pub(crate) fn part_endpoint<'m>(what: &'m dyn Says, endpoint: &'m str) -> Message<'m> {
    let english = format!("{what}, {endpoint}");
    Message::new("oauth.part.endpoint", english)
        .public("what", what.said())
        .public("endpoint", endpoint)
}

/// It follows one of the messages under `reason`, or that with another part after it. The fault is a message of its own that says what is wrong with the URL.
///
/// `oauth.part.fault`
pub(crate) fn part_fault<'m>(what: &'m dyn Says, fault: &'m dyn Says) -> Message<'m> {
    let english = format!("{what}: {fault}");
    Message::new("oauth.part.fault", english)
        .public("what", what.said())
        .public("fault", fault.said())
}

/// The access token is a text a program sends to show that it may use an API.
///
/// `oauth.refused.malformed`
pub(crate) const fn refused_malformed() -> Message<'static> {
    Message::plain("oauth.refused.malformed", "the access token is not written as its specification writes it")
}

/// Another kind of token was sent, such as one that says who a person is.
///
/// `oauth.refused.wrong_type`
pub(crate) const fn refused_wrong_type() -> Message<'static> {
    Message::plain("oauth.refused.wrong_type", "the token does not say it is an access token")
}

/// An algorithm is a way to sign.
///
/// `oauth.refused.wrong_algorithm`
pub(crate) const fn refused_wrong_algorithm() -> Message<'static> {
    Message::plain("oauth.refused.wrong_algorithm", "the access token is signed with an algorithm that is not accepted")
}

/// The issuer is the service that gave the token out.
///
/// `oauth.refused.wrong_issuer`
pub(crate) const fn refused_wrong_issuer() -> Message<'static> {
    Message::plain("oauth.refused.wrong_issuer", "the access token is of no issuer that is accepted")
}

/// Whoever sends such a token has to prove that a key is theirs.
///
/// `oauth.refused.bound`
pub(crate) const fn refused_bound() -> Message<'static> {
    Message::plain("oauth.refused.bound", "the access token is bound to a key, whose proof is not checked")
}

/// The access token is a text a program sends to show that it may use an API.
///
/// `oauth.refused.wrong_audience`
pub(crate) const fn refused_wrong_audience() -> Message<'static> {
    Message::plain("oauth.refused.wrong_audience", "the access token is not meant for this API")
}

/// The access token is a text a program sends to show that it may use an API.
///
/// `oauth.refused.expired`
pub(crate) const fn refused_expired() -> Message<'static> {
    Message::plain("oauth.refused.expired", "the access token has expired")
}

/// A token can name the time from which it is good.
///
/// `oauth.refused.not_yet_valid`
pub(crate) const fn refused_not_yet_valid() -> Message<'static> {
    Message::plain("oauth.refused.not_yet_valid", "the access token is not valid yet")
}

/// A token names the key it was signed with.
///
/// `oauth.refused.unknown_key`
pub(crate) const fn refused_unknown_key() -> Message<'static> {
    Message::plain("oauth.refused.unknown_key", "the access token names a key its issuer does not publish")
}

/// A token names the key it was signed with.
///
/// `oauth.refused.unfit_key`
pub(crate) const fn refused_unfit_key() -> Message<'static> {
    Message::plain("oauth.refused.unfit_key", "the key the access token names does not fit how it is signed")
}

/// A key checks the signature a token carries.
///
/// `oauth.refused.wrong_signature`
pub(crate) const fn refused_wrong_signature() -> Message<'static> {
    Message::plain("oauth.refused.wrong_signature", "the access token's signature is not its key's")
}

/// The issuer was asked about the token.
///
/// `oauth.refused.inactive`
pub(crate) const fn refused_inactive() -> Message<'static> {
    Message::plain("oauth.refused.inactive", "the access token's issuer says it is not active")
}

/// A scope is a part of an API a token is good for.
///
/// `oauth.refused.insufficient_scope`
pub(crate) const fn refused_insufficient_scope() -> Message<'static> {
    Message::plain("oauth.refused.insufficient_scope", "the access token lacks a scope that is asked for")
}

/// The reason is one of the messages under `reason`, with the parts after it.
///
/// `oauth.refused.unchecked`
pub(crate) fn refused_unchecked(reason: &dyn Says) -> Message<'_> {
    let english = format!("the access token could not be checked: {reason}");
    Message::new("oauth.refused.unchecked", english)
        .public("reason", reason.said())
}

/// No request was sent to the service.
///
/// `oauth.explained.unsent`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unsent", "Nothing was sent.")
}

/// The token was asked for at a service.
///
/// `oauth.explained.ungranted`
#[cfg(feature = "problem")]
pub(crate) const fn explained_ungranted() -> Sentence<'static> {
    Sentence::plain("oauth.explained.ungranted", "No token was given.")
}

/// The token is one a person or a program presented.
///
/// `oauth.explained.unchecked`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unchecked() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unchecked", "The token was not checked, and nothing it says was taken.")
}

/// The URL is the one the program was given. An endpoint is a URL of a service, and its metadata a document in which it describes itself.
///
/// `oauth.explained.endpoint`
#[cfg(feature = "problem")]
pub(crate) const fn explained_endpoint() -> Sentence<'static> {
    Sentence::plain("oauth.explained.endpoint", "Check that the URL is the service's token or metadata endpoint.")
}

/// OAuth is the name of the way a program is let in elsewhere.
///
/// `oauth.explained.bad_setting.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_setting_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.bad_setting.what", "A value for the OAuth request cannot be sent as it is.")
}

/// It is said before any request is sent.
///
/// `oauth.explained.bad_setting.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_setting_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.bad_setting.means", "Nothing was sent, so no token was asked for.")
}

/// A client is the program, and its id and secret are what it is known by; a scope is a part of an API a token is good for.
///
/// `oauth.explained.bad_setting.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_setting_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.bad_setting.todo", "Correct the client id, secret, scope or other value: none may be empty or named twice.")
}

/// OAuth is the name of the way a program is let in elsewhere. A credential is a password, a token or a key.
///
/// `oauth.explained.bad_url.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_url_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.bad_url.what", "The OAuth URL is not one a credential may be sent to.")
}

/// A credential is a password, a token or a key.
///
/// `oauth.explained.bad_url.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_url_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.bad_url.means", "Nothing was sent, so no credential left the application.")
}

/// A login is a name and a password before the host of a URL, and a fragment what follows its #.
///
/// `oauth.explained.bad_url.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_bad_url_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.bad_url.todo", "Use an https URL without a login or a fragment; http is taken for this machine alone unless it is allowed.")
}

/// OAuth is the name of the way a program is let in elsewhere.
///
/// `oauth.explained.refused.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.refused.what", "The OAuth service refused the request.")
}

/// A grant is the way a token is asked for, and a scope a part of an API it is good for.
///
/// `oauth.explained.refused.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.refused.todo", "Check the client's credentials, the grant and the scope against the service's error code.")
}

/// OAuth is the name of the way a program is let in elsewhere.
///
/// `oauth.explained.busy.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_busy_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.busy.what", "The OAuth service asked to be asked again later.")
}

/// A later request may be given one.
///
/// `oauth.explained.busy.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_busy_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.busy.means", "No token was given this time.")
}

/// The service named a time to wait.
///
/// `oauth.explained.busy.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_busy_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.busy.todo", "Ask again after the time it named.")
}

/// OAuth is the name of the way a program is let in elsewhere.
///
/// `oauth.explained.too_large.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.too_large.what", "The OAuth service answered with more than is read.")
}

/// The answer is that of the service.
///
/// `oauth.explained.too_large.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_large_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.too_large.means", "The answer was not read, so no token was taken from it.")
}

/// The specification is the standard the answer is held to.
///
/// `oauth.explained.malformed.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_malformed_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.malformed.what", "The OAuth answer is not written as its specification writes it.")
}

/// The answer is that of the service.
///
/// `oauth.explained.malformed.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_malformed_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.malformed.means", "Nothing was taken from it.")
}

/// OAuth is the name of the way a program is let in elsewhere.
///
/// `oauth.explained.tokenless.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tokenless_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.tokenless.what", "The OAuth service answered without a token that can be sent.")
}

/// A grant is the way a token is asked for.
///
/// `oauth.explained.tokenless.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_tokenless_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.tokenless.todo", "Check that the grant asks for an access token.")
}

/// The issuer is the service that gives out the tokens.
///
/// `oauth.explained.wrong_issuer.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_wrong_issuer_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.wrong_issuer.what", "The OAuth answer names another issuer than the one asked.")
}

/// The answer is one a browser or a service brought.
///
/// `oauth.explained.wrong_issuer.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_wrong_issuer_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.wrong_issuer.means", "Nothing was taken from it, as it may come from another service.")
}

/// The issuer is the name of a service, a setting of the application.
///
/// `oauth.explained.wrong_issuer.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_wrong_issuer_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.wrong_issuer.todo", "Set the issuer exactly as the service names itself.")
}

/// The metadata is a document in which an API describes itself.
///
/// `oauth.explained.wrong_resource.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_wrong_resource_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.wrong_resource.what", "The metadata names another API than the one it was asked for.")
}

/// The metadata is a document in which an API describes itself.
///
/// `oauth.explained.wrong_resource.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_wrong_resource_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.wrong_resource.means", "Nothing was taken from it, as it may describe another service.")
}

/// An API is named by its URL; the slash is the last character of it.
///
/// `oauth.explained.wrong_resource.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_wrong_resource_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.wrong_resource.todo", "Name the API exactly as its metadata names it, a trailing slash included.")
}

/// The state is a text the browser is sent with, and has to come back with.
///
/// `oauth.explained.wrong_state.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_wrong_state_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.wrong_state.what", "The browser came back with another state than it was sent with.")
}

/// Somebody else may have sent the browser here.
///
/// `oauth.explained.wrong_state.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_wrong_state_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.wrong_state.means", "The answer was refused, as it may not be one this application asked for.")
}

/// It is said to the person who is signing in.
///
/// `oauth.explained.wrong_state.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_wrong_state_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.wrong_state.todo", "Sign in again from the start.")
}

/// An assertion is a signed text by which a program shows who it is.
///
/// `oauth.explained.unsigned.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsigned_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unsigned.what", "The OAuth assertion could not be signed.")
}

/// An algorithm is a way to sign.
///
/// `oauth.explained.unsigned.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsigned_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unsigned.todo", "Check that the key is one the algorithm signs with.")
}

/// A request holds random bytes, so that nobody can guess it.
///
/// `oauth.explained.unrandom.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unrandom.what", "No random bytes could be drawn for the OAuth request.")
}

/// The host is the machine or the platform the application runs on.
///
/// `oauth.explained.unrandom.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unrandom_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unrandom.todo", "Check the host's source of random bytes.")
}

/// The provider is the service people sign in at.
///
/// `oauth.explained.unanswered.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unanswered.what", "Nothing answered the request for the provider's keys or after a token.")
}

/// The provider is the service people sign in at.
///
/// `oauth.explained.unanswered.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unanswered.means", "No token of the provider's can be checked until it answers.")
}

/// The two names are those of URLs in the metadata of the provider and stay as they are.
///
/// `oauth.explained.unanswered.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unanswered.todo", "Check that the jwks_uri and the introspection_endpoint of its metadata can be reached from here.")
}

/// The provider is the service people sign in at. A token names the key it was signed with.
///
/// `oauth.explained.unknown_key.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unknown_key_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unknown_key.what", "The token names a key its provider does not publish.")
}

/// It is said to the person who is signing in, and to whoever runs the application.
///
/// `oauth.explained.unknown_key.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unknown_key_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unknown_key.todo", "Sign in again; if it goes on, check that the token is the provider's.")
}

/// The provider is the service people sign in at.
///
/// `oauth.explained.unfit_key.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_key_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unfit_key.what", "The provider publishes no key that fits how the token is signed.")
}

/// The provider is the service people sign in at. An algorithm is a way to sign.
///
/// `oauth.explained.unfit_key.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_key_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.unfit_key.todo", "Check which algorithm the provider signs with and that its keys are for it.")
}

/// It follows what was wrong with the access token.
///
/// `oauth.explained.access.undone`
#[cfg(feature = "problem")]
pub(crate) const fn explained_access_undone() -> Sentence<'static> {
    Sentence::plain("oauth.explained.access.undone", "The request was not carried out.")
}

/// Whoever issued the token could not be asked about it.
///
/// `oauth.explained.access.unchecked.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_access_unchecked_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.access.unchecked.what", "The access token could not be checked.")
}

/// The fault is not that of whoever sent the request.
///
/// `oauth.explained.access.unchecked.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_access_unchecked_means() -> Sentence<'static> {
    Sentence::plain("oauth.explained.access.unchecked.means", "The request was not carried out, and the token may be good.")
}

/// The same request is likely to work.
///
/// `oauth.explained.access.unchecked.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_access_unchecked_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.access.unchecked.todo", "Send the request again later.")
}

/// A scope is a part of an API a token is good for.
///
/// `oauth.explained.access.scope.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_access_scope_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.access.scope.what", "The access token lacks a scope this request needs.")
}

/// The issuer is the service that gives out the tokens; the challenge is a part of the answer that names the scope.
///
/// `oauth.explained.access.scope.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_access_scope_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.access.scope.todo", "Ask the issuer for a token with the scope the challenge names.")
}

/// It is all whoever sent the token is told, whatever was wrong with it.
///
/// `oauth.explained.access.refused.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_access_refused_what() -> Sentence<'static> {
    Sentence::plain("oauth.explained.access.refused.what", "The access token is not accepted.")
}

/// An authorization server is a service that gives out tokens, and the metadata a document in which the API describes itself.
///
/// `oauth.explained.access.refused.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_access_refused_todo() -> Sentence<'static> {
    Sentence::plain("oauth.explained.access.refused.todo", "Ask one of the authorization servers the API's metadata names for another one, for this API, and send it as it is given.")
}

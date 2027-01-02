use std::error::Error as _;

use lunarlight_said::Says as _;

use super::*;

/// Every refusal, its name and what it says.
fn every() -> [(AccessTokenError, &'static str, &'static str); 14] {
    [
        (
            AccessTokenError::Malformed,
            "malformed",
            "the access token is not written as its specification writes it",
        ),
        (
            AccessTokenError::Type,
            "wrong_type",
            "the token does not say it is an access token",
        ),
        (
            AccessTokenError::Algorithm,
            "wrong_algorithm",
            "the access token is signed with an algorithm that is not accepted",
        ),
        (
            AccessTokenError::Issuer,
            "wrong_issuer",
            "the access token is of no issuer that is accepted",
        ),
        (
            AccessTokenError::Bound,
            "bound",
            "the access token is bound to a key, whose proof is not checked",
        ),
        (
            AccessTokenError::Audience,
            "wrong_audience",
            "the access token is not meant for this API",
        ),
        (
            AccessTokenError::Expired,
            "expired",
            "the access token has expired",
        ),
        (
            AccessTokenError::NotYet,
            "not_yet_valid",
            "the access token is not valid yet",
        ),
        (
            AccessTokenError::UnknownKey,
            "unknown_key",
            "the access token names a key its issuer does not publish",
        ),
        (
            AccessTokenError::UnfitKey,
            "unfit_key",
            "the key the access token names does not fit how it is signed",
        ),
        (
            AccessTokenError::Signature,
            "wrong_signature",
            "the access token's signature is not its key's",
        ),
        (
            AccessTokenError::Inactive,
            "inactive",
            "the access token's issuer says it is not active",
        ),
        (
            AccessTokenError::Scope,
            "insufficient_scope",
            "the access token lacks a scope that is asked for",
        ),
        (
            AccessTokenError::from(Error::from(Reason::Unanswered)),
            "unchecked",
            "the access token could not be checked: nothing answered the request",
        ),
    ]
}

#[test]
fn each_refusal_has_its_name_and_reads_as_a_sentence() {
    for (refused, name, says) in every() {
        assert_eq!(refused.kind(), name);
        assert_eq!(refused.to_string(), says);
    }
}

#[test]
fn a_challenge_tells_a_missing_scope_from_a_bad_token_and_nothing_more() {
    for (refused, name, _) in every() {
        let fault = match name {
            "unchecked" => None,
            "insufficient_scope" => Some(BearerFault::InsufficientScope),
            _ => Some(BearerFault::InvalidToken),
        };
        assert_eq!(refused.fault(), fault, "{name}");
    }
}

#[test]
fn only_a_key_that_is_not_there_is_the_tokens_fault() {
    for reason in [
        Reason::Unanswered,
        Reason::RateLimited,
        Reason::Busy,
        Reason::Malformed,
    ] {
        let error = Error::from(reason);
        let refused = AccessTokenError::from(error.clone());
        assert_eq!(refused.unchecked(), Some(&error));
        assert_eq!(
            refused.source().map(ToString::to_string),
            Some(error.to_string())
        );
    }
    for (reason, refused) in [
        (Reason::UnknownKey, AccessTokenError::UnknownKey),
        (Reason::UnfitKey, AccessTokenError::UnfitKey),
    ] {
        assert_eq!(AccessTokenError::from(Error::from(reason)), refused);
        assert_eq!(refused.unchecked(), None);
        assert!(refused.source().is_none());
    }
}

#[test]
fn each_refusal_of_a_jws_is_one_of_an_access_token() {
    for (error, refused) in [
        (JwsError::Malformed, AccessTokenError::Malformed),
        (JwsError::Critical, AccessTokenError::Malformed),
        (JwsError::Algorithm, AccessTokenError::Algorithm),
        (JwsError::UnknownKey, AccessTokenError::UnknownKey),
        (JwsError::UnfitKey, AccessTokenError::UnfitKey),
        (JwsError::UnusableKey, AccessTokenError::UnfitKey),
        (JwsError::WrongSignature, AccessTokenError::Signature),
    ] {
        assert_eq!(AccessTokenError::from(error), refused, "{error:?}");
    }
}

#[test]
fn each_refusal_says_its_id_and_the_reason_within_it() {
    for (refused, name, _) in every() {
        assert_eq!(refused.said().id(), format!("oauth.refused.{name}"));
    }
    assert_eq!(
        AccessTokenError::from(Error::from(Reason::Unanswered))
            .said()
            .json(),
        r#"{"id":"oauth.refused.unchecked","arguments":{"reason":{"id":"oauth.reason.unanswered","arguments":{}}}}"#
    );
}

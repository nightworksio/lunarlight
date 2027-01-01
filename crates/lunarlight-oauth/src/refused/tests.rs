use std::error::Error as _;

use lunarlight_said::Says as _;

use super::*;

/// Every refusal, its name and what it says.
fn every() -> [(Refused, &'static str, &'static str); 14] {
    [
        (
            Refused::Malformed,
            "malformed",
            "the access token is not written as its specification writes it",
        ),
        (
            Refused::Type,
            "wrong_type",
            "the token does not say it is an access token",
        ),
        (
            Refused::Algorithm,
            "wrong_algorithm",
            "the access token is signed with an algorithm that is not accepted",
        ),
        (
            Refused::Issuer,
            "wrong_issuer",
            "the access token is of no issuer that is accepted",
        ),
        (
            Refused::Bound,
            "bound",
            "the access token is bound to a key, whose proof is not checked",
        ),
        (
            Refused::Audience,
            "wrong_audience",
            "the access token is not meant for this API",
        ),
        (Refused::Expired, "expired", "the access token has expired"),
        (
            Refused::NotYet,
            "not_yet_valid",
            "the access token is not valid yet",
        ),
        (
            Refused::UnknownKey,
            "unknown_key",
            "the access token names a key its issuer does not publish",
        ),
        (
            Refused::UnfitKey,
            "unfit_key",
            "the key the access token names does not fit how it is signed",
        ),
        (
            Refused::Signature,
            "wrong_signature",
            "the access token's signature is not its key's",
        ),
        (
            Refused::Inactive,
            "inactive",
            "the access token's issuer says it is not active",
        ),
        (
            Refused::Scope,
            "insufficient_scope",
            "the access token lacks a scope that is asked for",
        ),
        (
            Refused::from(Error::from(Reason::Unanswered)),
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
        let refused = Refused::from(error.clone());
        assert_eq!(refused.unchecked(), Some(&error));
        assert_eq!(
            refused.source().map(ToString::to_string),
            Some(error.to_string())
        );
    }
    for (reason, refused) in [
        (Reason::UnknownKey, Refused::UnknownKey),
        (Reason::UnfitKey, Refused::UnfitKey),
    ] {
        assert_eq!(Refused::from(Error::from(reason)), refused);
        assert_eq!(refused.unchecked(), None);
        assert!(refused.source().is_none());
    }
}

#[test]
fn each_refusal_of_a_jws_is_one_of_an_access_token() {
    for (error, refused) in [
        (JwsError::Malformed, Refused::Malformed),
        (JwsError::Critical, Refused::Malformed),
        (JwsError::Algorithm, Refused::Algorithm),
        (JwsError::UnknownKey, Refused::UnknownKey),
        (JwsError::UnfitKey, Refused::UnfitKey),
        (JwsError::UnusableKey, Refused::UnfitKey),
        (JwsError::WrongSignature, Refused::Signature),
    ] {
        assert_eq!(Refused::from(error), refused, "{error:?}");
    }
}

#[test]
fn each_refusal_says_its_id_and_the_reason_within_it() {
    for (refused, name, _) in every() {
        assert_eq!(refused.said().id(), format!("oauth.refused.{name}"));
    }
    assert_eq!(
        Refused::from(Error::from(Reason::Unanswered)).said().json(),
        r#"{"id":"oauth.refused.unchecked","arguments":{"reason":{"id":"oauth.reason.unanswered","arguments":{}}}}"#
    );
}

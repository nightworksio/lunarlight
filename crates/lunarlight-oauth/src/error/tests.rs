use std::error::Error as _;

use lunarlight_crypto::Algorithm;
use lunarlight_said::Says as _;

use super::*;

#[test]
fn each_reason_has_its_name() {
    let names: Vec<&str> = [
        Reason::Setting,
        Reason::Url,
        Reason::Refused,
        Reason::RateLimited,
        Reason::Busy,
        Reason::TooLarge,
        Reason::Malformed,
        Reason::Tokenless,
        Reason::Issuer,
        Reason::Resource,
        Reason::State,
        Reason::Unsigned,
        Reason::Unrandom,
        Reason::Unanswered,
        Reason::UnknownKey,
        Reason::UnfitKey,
    ]
    .into_iter()
    .map(Reason::name)
    .collect();
    assert_eq!(
        names,
        [
            "bad_setting",
            "bad_url",
            "refused",
            "rate_limited",
            "busy",
            "too_large",
            "malformed",
            "tokenless",
            "wrong_issuer",
            "wrong_resource",
            "wrong_state",
            "unsigned",
            "unrandom",
            "unanswered",
            "unknown_key",
            "unfit_key"
        ]
    );
    assert_eq!(Error::from(Reason::Busy).kind(), "busy");
    assert_eq!(Error::from(Reason::Busy).reason(), Reason::Busy);
}

#[test]
fn a_service_is_waited_for_where_its_limit_is_reached_or_it_is_busy() {
    for (reason, wait) in [
        (Reason::RateLimited, true),
        (Reason::Busy, true),
        (Reason::Refused, false),
        (Reason::Unanswered, false),
    ] {
        assert_eq!(reason.is_wait(), wait, "{reason:?}");
    }
    assert_eq!(Reason::waited(429), Some(Reason::RateLimited));
    assert_eq!(Reason::waited(503), Some(Reason::Busy));
    for status in [200, 428, 430, 500, 502, 504] {
        assert_eq!(Reason::waited(status), None, "{status}");
    }
}

#[test]
fn a_refusal_says_its_code_its_number_and_its_status() {
    let refused = Error::refused(Some(400), Some("invalid_client"), Some(7_000_215));
    assert_eq!(
        refused.to_string(),
        "the service refused (400): invalid_client (7000215)"
    );
    assert_eq!(
        (refused.status(), refused.code(), refused.number()),
        (Some(400), Some("invalid_client"), Some(7_000_215))
    );
    assert_eq!(
        Error::refused(Some(401), Some("invalid_grant"), None).to_string(),
        "the service refused (401): invalid_grant"
    );
    assert_eq!(
        Error::refused(Some(400), None, Some(50034)).to_string(),
        "the service refused (400): 50034"
    );
    assert_eq!(
        Error::refused(None, None, None).to_string(),
        "the service refused"
    );
}

#[test]
fn a_service_that_asks_for_a_wait_says_how_long() {
    let limited = Error::waiting(Reason::RateLimited, 429, Some(Duration::from_secs(7)));
    assert_eq!(
        limited.to_string(),
        "the service's rate limit was reached (429), for 7s"
    );
    assert_eq!(limited.retry_after(), Some(Duration::from_secs(7)));
    let busy = Error::waiting(Reason::Busy, 503, None);
    assert_eq!(
        busy.to_string(),
        "the service asked to be asked again later (503)"
    );
    assert_eq!(busy.retry_after(), None);
}

#[test]
fn an_unsigned_assertion_carries_the_signers_reason() {
    let crypto = CryptoError::Unsupported {
        algorithm: Algorithm::Ed25519,
    };
    let unsigned = Error::unsigned(crypto.clone());
    assert_eq!(unsigned.crypto(), Some(&crypto));
    assert_eq!(
        unsigned.to_string(),
        format!("the assertion could not be signed: {crypto}")
    );
    assert_eq!(
        unsigned.source().map(ToString::to_string),
        Some(crypto.to_string())
    );
    assert!(Error::from(Reason::Setting).source().is_none());
    assert!(Error::from(Reason::Setting).crypto().is_none());
}

#[test]
fn every_reason_reads_as_the_end_of_a_sentence() {
    for (reason, says) in [
        (
            Reason::Setting,
            "a value given for it cannot be sent as it is",
        ),
        (Reason::Url, "a URL is not one a credential may be sent to"),
        (Reason::TooLarge, "the answer is longer than is read"),
        (
            Reason::Malformed,
            "the answer is not written as its specification writes it",
        ),
        (
            Reason::Tokenless,
            "the answer holds no token or code that can be sent",
        ),
        (
            Reason::Issuer,
            "the answer names another issuer than the one asked",
        ),
        (
            Reason::Resource,
            "the metadata names another API than the one it was asked for",
        ),
        (
            Reason::State,
            "the browser came back with another state than it was sent with",
        ),
        (Reason::Unrandom, "no random bytes could be drawn"),
        (Reason::Unanswered, "nothing answered the request"),
        (
            Reason::UnknownKey,
            "the provider publishes no key the token names",
        ),
        (
            Reason::UnfitKey,
            "the provider publishes no key that fits how the token is signed",
        ),
    ] {
        assert_eq!(Error::from(reason).to_string(), says);
    }
    assert_eq!(
        Error::from(lunarlight_rand::RandomError::unavailable("no source")).reason(),
        Reason::Unrandom
    );
}

/// What `error` says, as the JSON that leaves the program.
fn said(error: &Error) -> String {
    error.said().json()
}

#[test]
fn each_part_begins_with_the_one_before_and_a_services_words_are_private() {
    let reason = |name| format!(r#""what":{{"id":"oauth.reason.{name}","arguments":{{}}}}"#);
    let part =
        |name, given: &str| format!(r#"{{"id":"oauth.part.{name}","arguments":{{{given}}}}}"#);
    for error in [Reason::Setting, Reason::Busy, Reason::UnfitKey].map(Error::from) {
        assert_eq!(
            said(&error),
            format!(
                r#"{{"id":"oauth.reason.{}","arguments":{{}}}}"#,
                error.kind()
            )
        );
    }
    let refused = reason("refused");
    assert_eq!(
        said(&Error::refused(None, Some("invalid_grant"), None)),
        part("code", &format!(r#"{refused},"code":null"#))
    );
    assert_eq!(
        said(&Error::refused(None, None, Some(7))),
        part("number", &format!(r#"{refused},"number":7"#))
    );
    // The status is said around the reason, by http's message, before what
    // the service named it by.
    let answered = |name, status: u16| {
        format!(
            r#""what":{{"id":"http.answer.status","arguments":{{"fault":{{"id":"oauth.reason.{name}","arguments":{{}}}},"status":{status}}}}}"#
        )
    };
    assert_eq!(
        said(&Error::refused(Some(400), Some("invalid_grant"), Some(7))),
        part(
            "code_and_number",
            &format!(r#"{},"code":null,"number":7"#, answered("refused", 400))
        )
    );
    assert_eq!(
        said(&Error::waiting(
            Reason::Busy,
            503,
            Some(Duration::from_secs(7))
        )),
        part("wait", &format!(r#"{},"seconds":7"#, answered("busy", 503)))
    );
    let crypto = CryptoError::Unsupported {
        algorithm: Algorithm::Ed25519,
    };
    // A refusal is joined to its reason as every crate joins one.
    let joined =
        |name, given: &str| format!(r#"{{"id":"said.joined.{name}","arguments":{{{given}}}}}"#);
    assert_eq!(
        said(&Error::unsigned(crypto)),
        joined(
            "because_withheld",
            &format!(r#"{},"reason":null"#, reason("unsigned"))
        )
    );
    let unsigned = Error::unsigned(CryptoError::Refused { name: None });
    assert!(matches!(
        unsigned.said().arguments()[1].argument(),
        lunarlight_said::Argument::Said(within) if within.id() == "crypto.failure.refused"
    ));
    let endpoint = part(
        "endpoint",
        &format!(r#"{},"endpoint":"jwks_uri""#, reason("bad_url")),
    );
    let fault = Error::url(Fault::Plain).at_endpoint("jwks_uri");
    assert_eq!(
        said(&fault),
        joined(
            "because",
            &format!(r#""what":{endpoint},"reason":{{"id":"http.base.plain","arguments":{{}}}}"#)
        )
    );
    assert_eq!(
        fault.to_string(),
        "a URL is not one a credential may be sent to, jwks_uri: the URL is plain http to a host it may not be sent to"
    );
}

#[test]
fn an_answer_too_long_names_the_limit_that_held() {
    for (most, english) in [
        (1, "the answer is longer than is read, which is 1 byte"),
        (
            4096,
            "the answer is longer than is read, which is 4096 bytes",
        ),
    ] {
        let error = Error::from(TooLong::new(most));
        assert_eq!(error.to_string(), english);
        assert_eq!(
            said(&error),
            format!(
                r#"{{"id":"http.answer.limit","arguments":{{"fault":{{"id":"oauth.reason.too_large","arguments":{{}}}},"most":{most}}}}}"#
            )
        );
    }
}

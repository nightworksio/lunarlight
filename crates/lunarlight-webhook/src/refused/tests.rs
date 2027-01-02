use lunarlight_said::Says as _;

use super::*;

#[test]
fn every_refusal_has_a_kind_of_its_own_and_says_why() {
    let what = || "x-signature".to_owned();
    let all = [
        (
            VerifyError::Missing { what: what() },
            "missing",
            "no x-signature",
        ),
        (
            VerifyError::Repeated { what: what() },
            "repeated",
            "x-signature more than once",
        ),
        (
            VerifyError::Malformed { what: what() },
            "malformed",
            "x-signature is not in its form",
        ),
        (
            VerifyError::WrongSignature,
            "wrong_signature",
            "no key verifies",
        ),
        (
            VerifyError::OutsideTolerance {
                timing: Timing::Expired,
            },
            "outside_tolerance",
            "time is not accepted: it was signed too long ago",
        ),
        (VerifyError::Replayed, "replayed", "accepted before"),
        (VerifyError::Unidentified, "unidentified", "which delivery"),
        (
            VerifyError::Unkept {
                reason: SeenError::new("full"),
            },
            "unkept",
            "kept: full",
        ),
        (VerifyError::NoKey, "no_key", "no key"),
        (VerifyError::UnusableKey, "unusable_key", "writes its keys"),
        (VerifyError::UnknownKey, "unknown_key", "not known here"),
        (VerifyError::Unaddressed, "unaddressed", "address"),
        (VerifyError::Algorithm, "algorithm", "algorithm"),
        (VerifyError::Critical, "critical", "critical"),
        (
            VerifyError::UnfitKey,
            "unfit_key",
            "RSA keys the rules take",
        ),
        (VerifyError::WrongIssuer, "wrong_issuer", "issued by"),
        (VerifyError::WrongAudience, "wrong_audience", "issued for"),
        (
            VerifyError::WrongAccount,
            "wrong_account",
            "another account",
        ),
        (VerifyError::WrongNonce, "wrong_nonce", "another sign-in"),
        (VerifyError::StaleSignIn, "stale_sign_in", "longer ago"),
        (
            VerifyError::WrongClaim {
                what: "repository".to_owned(),
            },
            "wrong_claim",
            "of the claim repository",
        ),
    ];
    for (refused, kind, said) in all {
        assert_eq!(refused.kind(), kind);
        let message = refused.to_string();
        assert!(message.contains(said), "{kind} says: {message}");
    }
}

#[test]
fn a_credential_the_store_quotes_is_printed_nowhere() {
    let password = "hunter2-of-the-store";
    for said in [
        format!("could not connect to postgres://seen:{password}@db.example:5432/webhooks"),
        format!("connection refused: host=db.example user=seen password={password}"),
    ] {
        let refused = VerifyError::Unkept {
            reason: SeenError::new(said),
        };
        for shown in [refused.to_string(), format!("{refused:?}")] {
            assert!(!shown.contains(password), "{shown}");
            assert!(shown.contains("db.example"), "the rest is kept: {shown}");
        }
        assert_eq!(refused.kind(), "unkept");
        assert!(matches!(refused, VerifyError::Unkept { reason } if reason.kind() == "unkept"));
    }
}

#[test]
fn a_set_of_keys_that_cannot_be_read_is_a_key_that_cannot_be_used() {
    let unread = lunarlight_crypto::JwkSet::read(b"[]").unwrap_err();
    assert_eq!(VerifyError::from(unread), VerifyError::UnusableKey);
}

#[test]
fn every_timing_has_a_name_of_its_own_and_ends_a_sentence() {
    let names: Vec<&str> = Timing::ALL.iter().map(|timing| timing.name()).collect();
    assert_eq!(
        names,
        [
            "expired",
            "not_yet",
            "issued_ahead",
            "backward",
            "too_long",
            "no_expiry",
            "no_issue",
            "not_whole"
        ]
    );
    for timing in Timing::ALL {
        let refused = VerifyError::OutsideTolerance { timing };
        assert_eq!(refused.kind(), "outside_tolerance");
        let said = refused.to_string();
        assert!(said.ends_with(&format!(": it {timing}")), "{said}");
        assert!(!timing.to_string().ends_with('.'), "{timing}");
    }
}

/// A header is named in the open, and a store's own words are kept for
/// whoever runs it.
#[test]
fn what_a_refusal_says_keeps_the_words_of_a_store_private() {
    let said = |refused: VerifyError| refused.said().json();
    assert_eq!(
        said(VerifyError::Missing {
            what: "x-signature".to_owned()
        }),
        r#"{"id":"webhook.refused.missing","arguments":{"what":"x-signature"}}"#
    );
    assert_eq!(
        said(VerifyError::OutsideTolerance {
            timing: Timing::NotYet
        }),
        r#"{"id":"webhook.refused.outside_tolerance","arguments":{"timing":{"id":"webhook.timing.not_yet","arguments":{}}}}"#
    );
    assert_eq!(
        said(VerifyError::Unkept {
            reason: SeenError::new("no route to 10.0.0.7")
        }),
        r#"{"id":"webhook.refused.unkept","arguments":{"reason":{"id":"webhook.seen.failed","arguments":{"reason":null}}}}"#
    );
    assert_eq!(
        said(VerifyError::Unkept {
            reason: SeenError::unanswered()
        }),
        r#"{"id":"webhook.refused.unkept","arguments":{"reason":{"id":"webhook.seen.unanswered","arguments":{}}}}"#
    );
}

#[test]
fn a_store_that_says_nothing_of_its_failure_is_told_in_words_of_our_own() {
    for (error, shown) in [
        (SeenError::unanswered(), "the store did not answer"),
        (SeenError::unreadable(), "the store's answer cannot be read"),
    ] {
        assert_eq!(error.to_string(), shown);
        assert_eq!(error.kind(), "unkept");
        assert_eq!(
            VerifyError::Unkept { reason: error }.to_string(),
            format!("whether the delivery was accepted before could not be kept: {shown}")
        );
    }
}

#[cfg(feature = "id-token")]
#[test]
fn a_refused_token_is_refused_as_a_delivery_of_the_same_kind() {
    use lunarlight_openid::{Timing as Times, TokenError as Token};
    let what = || "id_token".to_owned();
    let pairs = [
        (
            Token::Malformed { what: what() },
            VerifyError::Malformed { what: what() },
        ),
        (Token::WrongSignature, VerifyError::WrongSignature),
        (Token::UnusableKey, VerifyError::UnusableKey),
        (Token::UnknownKey, VerifyError::UnknownKey),
        (Token::Algorithm, VerifyError::Algorithm),
        (Token::Critical, VerifyError::Critical),
        (Token::UnfitKey, VerifyError::UnfitKey),
        (Token::WrongIssuer, VerifyError::WrongIssuer),
        (Token::WrongAudience, VerifyError::WrongAudience),
        (Token::WrongNonce, VerifyError::WrongNonce),
        (Token::StaleSignIn, VerifyError::StaleSignIn),
        (
            Token::WrongClaim { what: what() },
            VerifyError::WrongClaim { what: what() },
        ),
    ];
    for (token, delivery) in pairs {
        assert_eq!(token.kind(), delivery.kind());
        assert_eq!(VerifyError::from(token), delivery);
    }
    for (token, delivery) in Times::ALL.into_iter().zip(Timing::ALL) {
        assert_eq!(token.name(), delivery.name());
        assert_eq!(
            VerifyError::from(Token::OutsideTolerance { timing: token }),
            VerifyError::OutsideTolerance { timing: delivery }
        );
    }
}

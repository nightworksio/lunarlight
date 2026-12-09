use super::*;

#[test]
fn every_refusal_has_a_kind_of_its_own_and_says_why() {
    let what = || "x-signature".to_owned();
    let all = [
        (
            Refused::Missing { what: what() },
            "missing",
            "no x-signature",
        ),
        (
            Refused::Repeated { what: what() },
            "repeated",
            "x-signature more than once",
        ),
        (
            Refused::Malformed { what: what() },
            "malformed",
            "x-signature is not in its form",
        ),
        (
            Refused::WrongSignature,
            "wrong_signature",
            "no key verifies",
        ),
        (Refused::OutsideTolerance, "outside_tolerance", "clock"),
        (Refused::Replayed, "replayed", "accepted before"),
        (Refused::Unidentified, "unidentified", "which delivery"),
        (
            Refused::Unkept {
                reason: SeenError::new("full"),
            },
            "unkept",
            "kept: full",
        ),
        (Refused::NoKey, "no_key", "no key"),
        (Refused::UnusableKey, "unusable_key", "writes its keys"),
        (Refused::UnknownKey, "unknown_key", "not known here"),
        (Refused::Unaddressed, "unaddressed", "address"),
        (Refused::Algorithm, "algorithm", "algorithm"),
        (Refused::WrongIssuer, "wrong_issuer", "issued by"),
        (Refused::WrongAudience, "wrong_audience", "issued for"),
        (Refused::WrongAccount, "wrong_account", "another account"),
        (Refused::WrongNonce, "wrong_nonce", "another sign-in"),
        (Refused::StaleSignIn, "stale_sign_in", "longer ago"),
        (
            Refused::WrongClaim {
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
        let refused = Refused::Unkept {
            reason: SeenError::new(said),
        };
        for shown in [refused.to_string(), format!("{refused:?}")] {
            assert!(!shown.contains(password), "{shown}");
            assert!(shown.contains("db.example"), "the rest is kept: {shown}");
        }
        assert_eq!(refused.kind(), "unkept");
        assert!(matches!(refused, Refused::Unkept { reason } if reason.kind() == "unkept"));
    }
}

#[test]
fn a_set_of_keys_that_cannot_be_read_is_a_key_that_cannot_be_used() {
    let unread = lunarlight_crypto::JwkSet::read(b"[]").unwrap_err();
    assert_eq!(Refused::from(unread), Refused::UnusableKey);
}

use std::collections::BTreeSet;
use std::error::Error as _;

use lunarlight_crypto::{Algorithm, CryptoError};
use lunarlight_rand::RandomError;
use lunarlight_said::Says as _;

use super::*;
use crate::testing::KINDS;

#[test]
fn each_kind_has_a_name_of_its_own_in_snake_case() {
    let names: BTreeSet<&str> = KINDS.iter().map(|kind| kind.name()).collect();
    assert_eq!(names.len(), KINDS.len());
    for name in names {
        assert!(
            name.bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
            "{name}"
        );
    }
}

#[test]
fn the_first_ten_refuse_a_presented_token_and_the_rest_are_the_callers() {
    let refused: Vec<Kind> = KINDS.into_iter().filter(|kind| kind.refused()).collect();
    assert_eq!(refused, KINDS[..10]);
}

#[test]
fn each_kind_says_what_went_wrong_with_its_bounds() {
    let said: BTreeSet<String> = KINDS.iter().map(ToString::to_string).collect();
    assert_eq!(said.len(), KINDS.len());
    assert!(Kind::BadKeyId.to_string().contains("1 to 64"));
    assert!(Kind::BadPurpose.to_string().contains("1 to 64"));
    assert!(Kind::WeakKey.to_string().contains("32 bytes"));
    assert!(Kind::BadLasts.to_string().contains("34560000 seconds"));
    for kind in [
        Kind::BadSubject,
        Kind::BadIssuer,
        Kind::BadAudience,
        Kind::BadLabel,
    ] {
        assert!(kind.to_string().contains("128 bytes"), "{kind}");
    }
}

#[test]
fn an_error_is_its_kind_and_says_what_a_port_said() {
    let error = Error::from(Kind::Expired);
    assert_eq!(error.reason(), Kind::Expired);
    assert_eq!(error.kind(), "expired");
    assert_eq!(error.to_string(), "the token has expired");
    assert!(error.cause().is_none());
    assert!(error.source().is_none());

    let refused = CryptoError::Unsupported {
        algorithm: Algorithm::Ed25519,
    };
    let error = Error::crypto(refused.clone());
    assert_eq!(error.kind(), "crypto");
    assert_eq!(error.cause(), Some(&refused));
    assert_eq!(
        error.to_string(),
        format!("the key could not sign or check the token: {refused}")
    );
    assert_eq!(error.source().unwrap().to_string(), refused.to_string());

    let unavailable = RandomError::unavailable("no entropy");
    let error = Error::random(unavailable.clone());
    assert_eq!(error.kind(), "unrandom");
    assert!(error.cause().is_none());
    assert_eq!(
        error.to_string(),
        format!("no random bytes could be drawn: {unavailable}")
    );
    assert_eq!(error.source().unwrap().to_string(), unavailable.to_string());
}

/// What a port said is a message of its own for the log, and in nothing that
/// leaves for whoever presented the token.
#[test]
fn what_an_error_says_is_an_id_and_a_ports_words_are_private() {
    for (error, id, within) in [
        (
            Error::crypto(CryptoError::Unsupported {
                algorithm: Algorithm::Ed25519,
            }),
            "token.because.crypto",
            "crypto.failure.unsupported",
        ),
        (
            Error::random(RandomError::unavailable("no entropy")),
            "said.unrandom.because",
            "rand.unavailable",
        ),
    ] {
        let said = format!(r#"{{"id":"{id}","arguments":{{"reason":null}}}}"#);
        assert_eq!(error.said().json(), said);
        assert!(
            matches!(
                error.said().arguments()[0].argument(),
                lunarlight_said::Argument::Said(why) if why.id() == within
            ),
            "{within}"
        );
    }
    for kind in KINDS {
        let group = if kind.refused() { "refused" } else { "unmade" };
        // Missing random bytes are said as every crate says them.
        let id = match kind {
            Kind::Unrandom => "said.refused.unrandom".to_owned(),
            _ => format!("token.{group}.{}", kind.name()),
        };
        assert_eq!(kind.said().id(), id);
        assert_eq!(Error::new(kind).said().id(), id);
    }
    assert_eq!(
        Kind::BadDigits.to_string(),
        "a code has 6 to 10 digits, and a TOTP code 6 to 8"
    );
    assert_eq!(
        Kind::BadSecret.to_string(),
        "a TOTP secret is not base32 of 16 to 64 bytes"
    );
    assert_eq!(
        Kind::BadStep.to_string(),
        "a TOTP step is not a whole number from 0 to 9007199254740991"
    );
}

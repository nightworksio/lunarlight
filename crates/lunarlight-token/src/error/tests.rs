use std::collections::BTreeSet;
use std::error::Error as _;

use lunarlight_crypto::{Algorithm, CryptoError};
use lunarlight_rand::RandomError;

use super::*;

const KINDS: [Kind; 18] = [
    Kind::Malformed,
    Kind::UnknownVersion,
    Kind::UnknownKey,
    Kind::BadSignature,
    Kind::WrongPurpose,
    Kind::NotYetValid,
    Kind::Expired,
    Kind::AlreadyUsed,
    Kind::BadKeyId,
    Kind::WeakKey,
    Kind::WrongKey,
    Kind::BadPurpose,
    Kind::BadLasts,
    Kind::BadSubject,
    Kind::BadTime,
    Kind::BadHash,
    Kind::Crypto,
    Kind::Unrandom,
];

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
fn the_first_eight_refuse_a_presented_token_and_the_rest_are_the_callers() {
    let refused: Vec<Kind> = KINDS.into_iter().filter(|kind| kind.refused()).collect();
    assert_eq!(refused, KINDS[..8]);
}

#[test]
fn each_kind_says_what_went_wrong_with_its_bounds() {
    let said: BTreeSet<String> = KINDS.iter().map(ToString::to_string).collect();
    assert_eq!(said.len(), KINDS.len());
    assert!(Kind::BadKeyId.to_string().contains("1 to 64"));
    assert!(Kind::BadPurpose.to_string().contains("1 to 64"));
    assert!(Kind::WeakKey.to_string().contains("32 bytes"));
    assert!(Kind::BadLasts.to_string().contains("34560000 seconds"));
    assert!(Kind::BadSubject.to_string().contains("128 bytes"));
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

    let unavailable = RandomError::Unavailable {
        detail: "no entropy".to_owned(),
    };
    let error = Error::random(unavailable.clone());
    assert_eq!(error.kind(), "unrandom");
    assert!(error.cause().is_none());
    assert_eq!(
        error.to_string(),
        format!("no random bytes could be drawn: {unavailable}")
    );
    assert_eq!(error.source().unwrap().to_string(), unavailable.to_string());
}

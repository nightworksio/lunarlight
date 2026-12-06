use lunarlight_crypto::{Curve, PublicKey, SharedKey};
use lunarlight_secret::Secret;

use super::*;
use crate::testing::{RFC7515_A1, RFC7515_A2, RFC7515_A3, RFC8037, example, ready};

fn verify(
    algorithm: Algorithm,
    key: VerifyingKey<'_>,
    message: &[u8],
    signature: &[u8],
) -> Result<bool, CryptoError> {
    ready(Ring::new().verify(algorithm, key, message, signature))
}

#[test]
fn every_published_signature_verifies_and_nothing_changed_does() {
    for (fixture, algorithm) in [
        (RFC7515_A1, Algorithm::HmacSha256),
        (RFC7515_A2, Algorithm::RsaPkcs1Sha256),
        (RFC7515_A3, Algorithm::EcdsaP256Sha256),
        (RFC8037, Algorithm::Ed25519),
    ] {
        let example = example(fixture);
        let key = example.key.verifying();
        let input = &example.input;
        let signature = &example.signature;
        assert_eq!(
            verify(algorithm, key, input, signature),
            Ok(true),
            "{algorithm}"
        );
        let mut changed = input.clone();
        changed[0] ^= 1;
        assert_eq!(
            verify(algorithm, key, &changed, signature),
            Ok(false),
            "{algorithm}"
        );
        let mut forged = signature.clone();
        forged[5] ^= 1;
        assert_eq!(
            verify(algorithm, key, input, &forged),
            Ok(false),
            "{algorithm}"
        );
        assert_eq!(
            verify(algorithm, key, input, &signature[1..]),
            Ok(false),
            "{algorithm}"
        );
        assert_eq!(verify(algorithm, key, input, &[]), Ok(false), "{algorithm}");
    }
}

#[test]
fn a_signature_of_another_padding_does_not_verify() {
    let example = example(RFC7515_A2);
    let key = example.key.verifying();
    for algorithm in [
        Algorithm::RsaPssSha256,
        Algorithm::RsaPkcs1Sha384,
        Algorithm::RsaPkcs1Sha512,
    ] {
        assert_eq!(
            verify(algorithm, key, &example.input, &example.signature),
            Ok(false),
            "{algorithm}"
        );
    }
}

#[test]
fn an_hmac_under_another_key_does_not_verify() {
    let example = example(RFC7515_A1);
    let other = SharedKey::from_text(&Secret::new("another".to_owned())).unwrap();
    assert_eq!(
        verify(
            Algorithm::HmacSha256,
            (&other).into(),
            &example.input,
            &example.signature
        ),
        Ok(false)
    );
    assert_eq!(
        verify(
            Algorithm::HmacSha512,
            example.key.verifying(),
            &example.input,
            &example.signature
        ),
        Ok(false)
    );
}

#[test]
fn an_rsa_key_outside_what_ring_checks_with_is_refused() {
    let short = PublicKey::rsa(&[0xff; 255], &[1, 0, 1]).unwrap();
    let long = PublicKey::rsa(&[0xff; 1025], &[1, 0, 1]).unwrap();
    let longest = PublicKey::rsa(&[0xff; 1024], &[1, 0, 1]).unwrap();
    let shortest = PublicKey::rsa(&[0xff; 256], &[1, 0, 1]).unwrap();
    for key in [&short, &long] {
        assert_eq!(
            verify(Algorithm::RsaPkcs1Sha256, key.into(), b"m", &[0; 256]),
            Err(CryptoError::Refused { name: None }),
            "{key:?}"
        );
    }
    for key in [&longest, &shortest] {
        assert_eq!(
            verify(Algorithm::RsaPkcs1Sha256, key.into(), b"m", &[0; 256]),
            Ok(false),
            "{key:?}"
        );
    }
}

#[test]
fn a_key_of_another_kind_than_the_algorithm_s_is_named() {
    let example = example(RFC7515_A2);
    assert_eq!(
        verify(
            Algorithm::EcdsaP256Sha256,
            example.key.verifying(),
            b"m",
            b"s"
        ),
        Err(CryptoError::WrongKey {
            algorithm: Algorithm::EcdsaP256Sha256,
            name: None
        })
    );
    let p384 = PublicKey::ec(Curve::P384, &[[4].as_slice(), &[1; 96]].concat()).unwrap();
    assert_eq!(
        verify(Algorithm::EcdsaP256Sha256, (&p384).into(), b"m", b"s"),
        Err(CryptoError::WrongKey {
            algorithm: Algorithm::EcdsaP256Sha256,
            name: None
        })
    );
    assert_eq!(
        verify(Algorithm::EcdsaP384Sha384, (&p384).into(), b"m", &[0; 96]),
        Ok(false),
        "not a point on the curve"
    );
}

#[test]
fn each_algorithm_has_its_verification_and_no_other() {
    assert!(rsa(Algorithm::Ed25519).is_none());
    assert!(unparsed(Algorithm::RsaPssSha256).is_none());
    assert_eq!(
        bytes(Algorithm::HmacSha256, &[7; 32], b"m", b"s"),
        Err(CryptoError::Unsupported {
            algorithm: Algorithm::HmacSha256
        })
    );
}

use lunarlight_crypto::{SharedKey, VerifyingKey};
use lunarlight_secret::Secret;
use ring::rand::SystemRandom;

use super::*;
use crate::testing::{
    EC_SPKI, ED_SPKI, RFC7515_A1, RFC7515_A2, RFC7515_A3, RFC8037, RFC8410_PRIVATE,
    RFC8410_PRIVATE_V2, RFC8410_PUBLIC, RSA_SPKI, example, private, ready,
};

fn sign(algorithm: Algorithm, key: SigningKey<'_>, message: &[u8]) -> Result<Vec<u8>, CryptoError> {
    ready(Ring::new().sign(algorithm, key, message))
}

fn verify(algorithm: Algorithm, key: &PublicKey, message: &[u8], signature: &[u8]) -> bool {
    ready(Verifier::verify(
        &Ring::new(),
        algorithm,
        key.into(),
        message,
        signature,
    ))
    .unwrap()
}

use lunarlight_crypto::Verifier;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        std::fmt::Write::write_fmt(&mut out, format_args!("{byte:02x}")).unwrap();
        out
    })
}

#[test]
fn an_hmac_is_rfc_4231_s() {
    let key = SharedKey::from_text(&Secret::named("K", "Jefe".to_owned())).unwrap();
    let data = b"what do ya want for nothing?";
    for (algorithm, expected) in [
        (
            Algorithm::HmacSha256,
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
        ),
        (
            Algorithm::HmacSha384,
            "af45d2e376484031617f78d2b58a6b1b9c7ef464f5a01b47e42ec3736322445e8e2240ca5e69e2c78b3239ecfab21649",
        ),
        (
            Algorithm::HmacSha512,
            "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea2505549758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737",
        ),
    ] {
        assert_eq!(
            hex(&sign(algorithm, (&key).into(), data).unwrap()),
            expected
        );
    }
}

#[test]
fn a_deterministic_signature_is_the_one_its_rfc_prints() {
    for (fixture, algorithm) in [
        (RFC7515_A1, Algorithm::HmacSha256),
        (RFC7515_A2, Algorithm::RsaPkcs1Sha256),
        (RFC8037, Algorithm::Ed25519),
    ] {
        let example = example(fixture);
        let key = example.key.signing().unwrap();
        assert_eq!(
            sign(algorithm, key, &example.input).unwrap(),
            example.signature,
            "{algorithm}"
        );
    }
}

#[test]
fn every_algorithm_signs_what_its_public_key_verifies() {
    let random = SystemRandom::new();
    let p384 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P384_SHA384_FIXED_SIGNING, &random).unwrap();
    let p384 = PrivateKey::from_pkcs8(Secret::new(p384.as_ref().to_vec())).unwrap();
    let rsa = example(RFC7515_A2).key;
    let ec = example(RFC7515_A3).key;
    let ed = example(RFC8037).key;
    for (algorithm, key) in [
        (Algorithm::RsaPkcs1Sha256, rsa.private().unwrap()),
        (Algorithm::RsaPkcs1Sha384, rsa.private().unwrap()),
        (Algorithm::RsaPkcs1Sha512, rsa.private().unwrap()),
        (Algorithm::RsaPssSha256, rsa.private().unwrap()),
        (Algorithm::RsaPssSha384, rsa.private().unwrap()),
        (Algorithm::RsaPssSha512, rsa.private().unwrap()),
        (Algorithm::EcdsaP256Sha256, ec.private().unwrap()),
        (Algorithm::EcdsaP384Sha384, &p384),
        (Algorithm::Ed25519, ed.private().unwrap()),
    ] {
        let signature = sign(algorithm, key.into(), b"message").unwrap();
        let public = ready(Ring::new().public(key)).unwrap();
        assert!(
            verify(algorithm, &public, b"message", &signature),
            "{algorithm}"
        );
        assert!(
            !verify(algorithm, &public, b"massage", &signature),
            "{algorithm}"
        );
    }
}

#[test]
fn an_ecdsa_signature_is_r_and_s_at_the_curve_s_length() {
    let ec = example(RFC7515_A3).key;
    let signature = sign(Algorithm::EcdsaP256Sha256, ec.signing().unwrap(), b"m").unwrap();
    assert_eq!(signature.len(), 64);
}

#[test]
fn a_private_key_s_public_half_is_the_one_published_for_it() {
    for (key, published) in [
        (example(RFC7515_A2).key, RSA_SPKI),
        (example(RFC7515_A3).key, EC_SPKI),
        (example(RFC8037).key, ED_SPKI),
    ] {
        let public = ready(Ring::new().public(key.private().unwrap())).unwrap();
        assert_eq!(public, PublicKey::from_pem(published).unwrap());
    }
    let rfc8410 = private("ED", RFC8410_PRIVATE);
    assert_eq!(
        ready(Ring::new().public(&rfc8410)).unwrap(),
        PublicKey::from_pem(RFC8410_PUBLIC).unwrap()
    );
}

#[test]
fn a_key_of_another_kind_than_the_algorithm_s_is_named() {
    let shared = SharedKey::from_text(&Secret::named("HOOK", "Jefe".to_owned())).unwrap();
    assert_eq!(
        sign(Algorithm::Ed25519, (&shared).into(), b"m"),
        Err(CryptoError::WrongKey {
            algorithm: Algorithm::Ed25519,
            name: Some("HOOK".to_owned())
        })
    );
    let ed = example(RFC8037).key;
    assert!(matches!(
        sign(Algorithm::EcdsaP256Sha256, ed.signing().unwrap(), b"m"),
        Err(CryptoError::WrongKey { .. })
    ));
}

/// The RSA key of eight small numbers, which reads as PKCS#1 and is no key
/// ring signs with.
fn toy_rsa() -> PrivateKey {
    let pkcs1 = [
        0x30, 0x1c, 0x02, 0x01, 0x00, 0x02, 0x02, 0x00, 0xc5, 0x02, 0x01, 0x03, 0x02, 0x01, 0x05,
        0x02, 0x01, 0x07, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x0d, 0x02, 0x01, 0x11, 0x02, 0x01, 0x13,
    ];
    PrivateKey::from_pkcs1(&Secret::named("TOY", pkcs1.to_vec())).unwrap()
}

#[test]
fn a_key_ring_refuses_is_refused_by_its_name() {
    let toy = toy_rsa();
    let refused = Err(CryptoError::Refused {
        name: Some("TOY".to_owned()),
    });
    assert_eq!(
        sign(Algorithm::RsaPkcs1Sha256, (&toy).into(), b"m"),
        refused
    );
    assert_eq!(
        ready(Ring::new().public(&toy)).map(|_| ()),
        refused.map(|_: Vec<u8>| ())
    );
    let jwk = |d: &str| {
        let fixture: serde_json::Value = serde_json::from_str(RFC7515_A3).unwrap();
        let mut jwk = fixture["jwk"].clone();
        jwk["d"] = d.into();
        lunarlight_crypto::Jwk::read_secret(&Secret::named("EC", jwk.to_string())).unwrap()
    };
    let mismatched = jwk("870MB6gfuTJ4HtUnUvYMyJpr5eUZNP4Bk43bVdj3eAE");
    let mismatched = mismatched.private().unwrap();
    let refused = CryptoError::Refused {
        name: Some("EC".to_owned()),
    };
    assert_eq!(
        sign(Algorithm::EcdsaP256Sha256, mismatched.into(), b"m"),
        Err(refused.clone())
    );
    assert_eq!(ready(Ring::new().public(mismatched)), Err(refused));
}

#[test]
fn an_ed25519_key_of_version_2_with_attributes_is_read_as_rfc_8410_writes_it() {
    let v2 = private("ED", RFC8410_PRIVATE_V2);
    assert_eq!(
        ready(Ring::new().public(&v2)).unwrap(),
        PublicKey::from_pem(RFC8410_PUBLIC).unwrap()
    );
    let signature = sign(Algorithm::Ed25519, (&v2).into(), b"m").unwrap();
    let v1 = private("ED", RFC8410_PRIVATE);
    assert_eq!(
        sign(Algorithm::Ed25519, (&v1).into(), b"m").unwrap(),
        signature
    );
}

#[test]
fn an_rsa_signature_is_as_long_as_the_modulus() {
    let rsa = example(RFC7515_A2).key;
    for algorithm in [Algorithm::RsaPssSha512, Algorithm::RsaPkcs1Sha384] {
        let signature = sign(algorithm, rsa.signing().unwrap(), b"m").unwrap();
        assert_eq!(signature.len(), 256);
    }
    let _ = VerifyingKey::from(rsa.public().unwrap());
}

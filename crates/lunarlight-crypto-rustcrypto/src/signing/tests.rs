use lunarlight_crypto::SharedKey;
use lunarlight_secret::Secret;
use lunarlight_testkit::vectors::hex;

use super::*;
use crate::testing::pure;

fn sign(algorithm: Algorithm, key: SigningKey<'_>, message: &[u8]) -> Result<Vec<u8>, CryptoError> {
    pure().signed(algorithm, key, message)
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
fn an_hmac_is_made_over_each_hash_under_a_key_of_any_length() {
    for (algorithm, length) in [
        (Algorithm::HmacSha256, 32),
        (Algorithm::HmacSha384, 48),
        (Algorithm::HmacSha512, 64),
    ] {
        for key in [&[1][..], &[7; 200]] {
            let key = SharedKey::new(Secret::new(key.to_vec())).unwrap();
            let made = sign(algorithm, (&key).into(), b"m").unwrap();
            assert_eq!(made.len(), length);
        }
    }
}

/// What signs with a private key, which every family of algorithms is on for.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
mod asymmetric {
    use lunarlight_crypto::{Curve, Jwk, KeyKind, Verifier};
    use lunarlight_testkit::{FakeRandom, answered};

    use super::*;
    use crate::testing::{
        EC_SEC1, EC_SPKI, ED_SPKI, RFC7515_A1, RFC7515_A2, RFC7515_A3, RFC8037, RFC8410_PRIVATE,
        RFC8410_PRIVATE_V2, RFC8410_PUBLIC, RSA_SPKI, base64, example, private, rfc6979,
    };

    fn verify(algorithm: Algorithm, key: &PublicKey, message: &[u8], signature: &[u8]) -> bool {
        RustCrypto::verifying()
            .verified(algorithm, key.into(), message, signature)
            .unwrap()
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
        let rsa = example(RFC7515_A2).key;
        let ec = example(RFC7515_A3).key;
        let wide = rfc6979(true);
        let ed = example(RFC8037).key;
        for (algorithm, key) in [
            (Algorithm::RsaPkcs1Sha256, rsa.private().unwrap()),
            (Algorithm::RsaPkcs1Sha384, rsa.private().unwrap()),
            (Algorithm::RsaPkcs1Sha512, rsa.private().unwrap()),
            (Algorithm::RsaPssSha256, rsa.private().unwrap()),
            (Algorithm::RsaPssSha384, rsa.private().unwrap()),
            (Algorithm::RsaPssSha512, rsa.private().unwrap()),
            (Algorithm::EcdsaP256Sha256, ec.private().unwrap()),
            (Algorithm::EcdsaP256Sha384, ec.private().unwrap()),
            (Algorithm::EcdsaP384Sha256, wide.private().unwrap()),
            (Algorithm::EcdsaP384Sha384, wide.private().unwrap()),
            (Algorithm::Ed25519, ed.private().unwrap()),
        ] {
            let signature = sign(algorithm, key.into(), b"message").unwrap();
            let public = pure().public_half(key).unwrap();
            assert!(
                verify(algorithm, &public, b"message", &signature),
                "{algorithm}"
            );
            assert!(
                !verify(algorithm, &public, b"massage", &signature),
                "{algorithm}"
            );
            // Each algorithm's own hash and padding, and no other's, of
            // those this build checks.
            for other in Algorithm::ALL {
                if other != algorithm && other.key() == algorithm.key() {
                    let checked = RustCrypto::verifying().verified(
                        other,
                        (&public).into(),
                        b"message",
                        &signature,
                    );
                    assert_ne!(checked, Ok(true), "{algorithm} as {other}");
                }
            }
        }
    }

    #[test]
    fn the_port_answers_what_the_plain_methods_answer() {
        let pure = pure();
        let ed = example(RFC8037).key;
        let key = ed.private().unwrap();
        assert_eq!(
            answered(pure.sign(Algorithm::Ed25519, key.into(), b"m")).unwrap(),
            pure.signed(Algorithm::Ed25519, key.into(), b"m")
        );
        assert_eq!(answered(pure.public(key)).unwrap(), pure.public_half(key));
        let signature = pure.signed(Algorithm::Ed25519, key.into(), b"m").unwrap();
        let public = pure.public_half(key).unwrap();
        assert_eq!(
            answered(pure.verify(Algorithm::Ed25519, (&public).into(), b"m", &signature)).unwrap(),
            Ok(true)
        );
    }

    #[test]
    fn an_ecdsa_signature_is_r_and_s_at_the_curve_s_length_and_the_same_each_time() {
        for (key, algorithm, curve) in [
            (rfc6979(false), Algorithm::EcdsaP256Sha256, Curve::P256),
            (rfc6979(true), Algorithm::EcdsaP384Sha384, Curve::P384),
        ] {
            let signature = sign(algorithm, key.signing().unwrap(), b"m").unwrap();
            assert_eq!(signature.len(), curve.signature_length());
            assert_eq!(
                sign(algorithm, key.signing().unwrap(), b"m").unwrap(),
                signature
            );
            assert_eq!(key.kind(), KeyKind::Ec(curve));
        }
    }

    #[test]
    fn a_pss_signature_is_salted_afresh_and_a_pkcs1_signature_is_not() {
        let rsa = example(RFC7515_A2).key;
        let key = rsa.signing().unwrap();
        let pure = pure();
        let first = pure.signed(Algorithm::RsaPssSha256, key, b"m").unwrap();
        let second = pure.signed(Algorithm::RsaPssSha256, key, b"m").unwrap();
        assert_ne!(first, second);
        let first = pure.signed(Algorithm::RsaPkcs1Sha256, key, b"m").unwrap();
        let second = pure.signed(Algorithm::RsaPkcs1Sha256, key, b"m").unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn an_rsa_signature_is_not_made_without_random_bytes() {
        let rsa = example(RFC7515_A2).key;
        let none = RustCrypto::new(FakeRandom::of([]));
        for algorithm in [Algorithm::RsaPssSha256, Algorithm::RsaPkcs1Sha256] {
            assert_eq!(
                none.signed(algorithm, rsa.signing().unwrap(), b"m"),
                Err(CryptoError::Refused { name: None }),
                "{algorithm}"
            );
        }
        // What draws nothing is signed all the same.
        let ed = example(RFC8037).key;
        assert!(
            none.signed(Algorithm::Ed25519, ed.signing().unwrap(), b"m")
                .is_ok()
        );
        assert!(none.public_half(rsa.private().unwrap()).is_ok());
    }

    #[test]
    fn a_private_key_s_public_half_is_the_one_published_for_it() {
        for (key, published) in [
            (example(RFC7515_A2).key, RSA_SPKI),
            (example(RFC7515_A3).key, EC_SPKI),
            (example(RFC8037).key, ED_SPKI),
        ] {
            let public = pure().public_half(key.private().unwrap()).unwrap();
            assert_eq!(public, PublicKey::from_pem(published).unwrap());
            assert_eq!(Some(&public), key.public());
        }
        let wide = rfc6979(true);
        assert_eq!(
            Some(&pure().public_half(wide.private().unwrap()).unwrap()),
            wide.public()
        );
        let rfc8410 = private("ED", RFC8410_PRIVATE);
        assert_eq!(
            pure().public_half(&rfc8410).unwrap(),
            PublicKey::from_pem(RFC8410_PUBLIC).unwrap()
        );
    }

    #[test]
    fn a_sec1_key_signs_as_the_same_key_in_pkcs8_does() {
        let sec1 = PrivateKey::from_sec1(&Secret::new(base64(EC_SEC1))).unwrap();
        let pkcs8 = example(RFC7515_A3).key;
        assert_eq!(
            sign(Algorithm::EcdsaP256Sha256, (&sec1).into(), b"m").unwrap(),
            sign(Algorithm::EcdsaP256Sha256, pkcs8.signing().unwrap(), b"m").unwrap()
        );
        assert_eq!(
            pure().public_half(&sec1).unwrap(),
            PublicKey::from_pem(EC_SPKI).unwrap()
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
        assert!(matches!(
            sign(Algorithm::HmacSha256, ed.signing().unwrap(), b"m"),
            Err(CryptoError::WrongKey { .. })
        ));
    }

    /// The RSA key of eight small numbers, which reads as PKCS#1 and is no key
    /// a signature is made with.
    fn toy_rsa() -> PrivateKey {
        let pkcs1 = [
            0x30, 0x1c, 0x02, 0x01, 0x00, 0x02, 0x02, 0x00, 0xc5, 0x02, 0x01, 0x03, 0x02, 0x01,
            0x05, 0x02, 0x01, 0x07, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x0d, 0x02, 0x01, 0x11, 0x02,
            0x01, 0x13,
        ];
        PrivateKey::from_pkcs1(&Secret::named("TOY", pkcs1.to_vec())).unwrap()
    }

    /// The key of RFC 7515 A.3 with another private value, or of RFC 8037 with
    /// another seed, under the public key that is not its own.
    fn mismatched(fixture: &str, private: &str, name: &str) -> Jwk {
        let fixture: serde_json::Value = serde_json::from_str(fixture).unwrap();
        let mut jwk = fixture["jwk"].clone();
        jwk["d"] = private.into();
        Jwk::read_secret(&Secret::named(name, jwk.to_string())).unwrap()
    }

    #[test]
    fn a_key_the_library_refuses_is_refused_by_its_name() {
        let toy = toy_rsa();
        let refused = CryptoError::Refused {
            name: Some("TOY".to_owned()),
        };
        assert_eq!(
            sign(Algorithm::RsaPkcs1Sha256, (&toy).into(), b"m"),
            Err(refused.clone())
        );
        assert_eq!(pure().public_half(&toy), Err(refused));
        let other = "870MB6gfuTJ4HtUnUvYMyJpr5eUZNP4Bk43bVdj3eAE";
        let ec = mismatched(RFC7515_A3, other, "EC");
        let ec = ec.private().unwrap();
        let refused = CryptoError::Refused {
            name: Some("EC".to_owned()),
        };
        assert_eq!(
            sign(Algorithm::EcdsaP256Sha256, ec.into(), b"m"),
            Err(refused.clone())
        );
        assert_eq!(pure().public_half(ec), Err(refused));
    }

    #[test]
    fn an_rsa_key_shorter_than_the_floor_neither_signs_nor_shows_its_public_half() {
        let rsa = example(RFC7515_A2).key;
        let key = rsa.private().unwrap();
        let strict = pure().taking_rsa_from(2049);
        assert_eq!(
            strict.signed(Algorithm::RsaPkcs1Sha256, key.into(), b"m"),
            Err(CryptoError::Refused { name: None })
        );
        assert_eq!(
            strict.public_half(key),
            Err(CryptoError::Refused { name: None })
        );
        let exact = pure().taking_rsa_from(2048);
        assert!(
            exact
                .signed(Algorithm::RsaPkcs1Sha256, key.into(), b"m")
                .is_ok()
        );
        assert!(exact.public_half(key).is_ok());
    }

    #[test]
    fn an_ed25519_key_of_version_2_with_attributes_is_read_as_rfc_8410_writes_it() {
        let v2 = private("ED", RFC8410_PRIVATE_V2);
        assert_eq!(
            pure().public_half(&v2).unwrap(),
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
    fn an_ed25519_key_that_carries_another_s_public_key_is_refused() {
        let mut der = base64(RFC8410_PRIVATE_V2);
        let last = der.len() - 1;
        der[last] ^= 1;
        let key = PrivateKey::from_pkcs8(Secret::named("ED", der)).unwrap();
        let refused = CryptoError::Refused {
            name: Some("ED".to_owned()),
        };
        assert_eq!(
            sign(Algorithm::Ed25519, (&key).into(), b"m"),
            Err(refused.clone())
        );
        assert_eq!(pure().public_half(&key), Err(refused));
    }

    #[test]
    fn an_rsa_signature_is_as_long_as_the_modulus() {
        let rsa = example(RFC7515_A2).key;
        for algorithm in [Algorithm::RsaPssSha512, Algorithm::RsaPkcs1Sha384] {
            let signature = sign(algorithm, rsa.signing().unwrap(), b"m").unwrap();
            assert_eq!(signature.len(), 256);
        }
    }
}

/// A build without ECDSA gives no public half of a key on its curves, and
/// says so by the key's kind, and no key of a kind it carries is refused
/// that way.
#[cfg(not(feature = "ecdsa"))]
#[test]
fn a_kind_the_build_carries_nothing_for_is_named_and_not_refused() {
    use lunarlight_crypto::{Curve, KeyKind};
    let point = [[4].as_slice(), &[1; 64]].concat();
    let key = PrivateKey::from_ec(Curve::P256, &Secret::named("EC", vec![1; 32]), &point).unwrap();
    assert_eq!(
        pure().public_half(&key),
        Err(CryptoError::UnsupportedKey {
            kind: KeyKind::Ec(Curve::P256),
            name: Some("EC".to_owned()),
        })
    );
}

use lunarlight_crypto::SharedKey;
use lunarlight_secret::Secret;

use super::*;
use crate::testing::{RFC7515_A1, example};

fn verify(
    algorithm: Algorithm,
    key: VerifyingKey<'_>,
    message: &[u8],
    signature: &[u8],
) -> Result<bool, CryptoError> {
    RustCrypto::verifying().verified(algorithm, key, message, signature)
}

#[test]
fn an_hmac_under_another_key_or_over_another_hash_does_not_verify() {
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
    for algorithm in [Algorithm::HmacSha384, Algorithm::HmacSha512] {
        assert_eq!(
            verify(
                algorithm,
                example.key.verifying(),
                &example.input,
                &example.signature
            ),
            Ok(false)
        );
    }
}

#[test]
fn an_hmac_over_each_hash_holds_only_whole() {
    for algorithm in [
        Algorithm::HmacSha256,
        Algorithm::HmacSha384,
        Algorithm::HmacSha512,
    ] {
        let key = SharedKey::new(Secret::new(vec![7; 20])).unwrap();
        let other = SharedKey::new(Secret::new(vec![8; 20])).unwrap();
        let made = crate::testing::pure()
            .signed(algorithm, (&key).into(), b"m")
            .unwrap();
        let holds = |key: &SharedKey, message: &[u8], signature: &[u8]| {
            verify(algorithm, key.into(), message, signature).unwrap()
        };
        assert!(holds(&key, b"m", &made));
        assert!(!holds(&other, b"m", &made));
        assert!(!holds(&key, b"n", &made));
        assert!(!holds(&key, b"m", &made[..made.len() - 1]));
    }
}

/// What is checked with a public key, which every family of algorithms is on for.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
mod asymmetric {
    use lunarlight_crypto::{Curve, PublicKey};

    use super::*;
    use crate::testing::{RFC7515_A2, RFC7515_A3, RFC8037};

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
    fn a_signature_of_another_padding_or_hash_does_not_verify() {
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

    /// An RSA key of `bits` bits, with an odd modulus that is no product of two
    /// primes anyone knows.
    fn rsa_of(bits: usize) -> PublicKey {
        let mut modulus = vec![0xff; bits.div_ceil(8)];
        modulus[0] = 0xff >> bits.next_multiple_of(8).saturating_sub(bits);
        let key = PublicKey::rsa(&modulus, &[1, 0, 1]).unwrap();
        assert_eq!(key.bits(), bits);
        key
    }

    #[test]
    fn an_rsa_key_outside_the_sizes_that_are_taken_is_refused() {
        let refused = Err(CryptoError::Refused { name: None });
        let check = |pure: &RustCrypto<()>, bits: usize| {
            pure.verified(
                Algorithm::RsaPkcs1Sha256,
                (&rsa_of(bits)).into(),
                b"m",
                &[0; 256],
            )
        };
        let default = RustCrypto::verifying();
        assert_eq!(check(&default, 2047), refused);
        assert_eq!(check(&default, 2048), Ok(false));
        assert_eq!(check(&default, 8192), Ok(false));
        assert_eq!(check(&default, 8193), refused);
        let lower = RustCrypto::verifying().taking_rsa_from(2041);
        assert_eq!(check(&lower, 2040), refused);
        assert_eq!(check(&lower, 2041), Ok(false));
        let lowest = RustCrypto::verifying().taking_rsa_from(0);
        assert_eq!(check(&lowest, 1023), refused);
        assert_eq!(check(&lowest, 1024), Ok(false));
    }

    #[test]
    fn an_rsa_key_whose_numbers_make_no_key_is_refused() {
        let refused = Err(CryptoError::Refused { name: None });
        let check = |modulus: &[u8], exponent: &[u8]| {
            let key = PublicKey::rsa(modulus, exponent).unwrap();
            verify(Algorithm::RsaPssSha256, (&key).into(), b"m", &[0; 256])
        };
        let odd = [0xff; 256];
        let mut even = odd;
        even[255] = 0xfe;
        assert_eq!(check(&odd, &[1, 0, 1]), Ok(false));
        assert_eq!(check(&even, &[1, 0, 1]), refused);
        assert_eq!(check(&odd, &[1]), refused);
        assert_eq!(check(&odd, &[2]), refused);
        assert_eq!(check(&odd, &[3]), Ok(false));
        assert_eq!(check(&odd, &[1, 0xff, 0xff, 0xff, 0xff]), Ok(false));
        assert_eq!(check(&odd, &[2, 0, 0, 0, 0]), refused);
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
        let shared = SharedKey::new(Secret::named("HOOK", vec![1])).unwrap();
        assert_eq!(
            verify(Algorithm::Ed25519, (&shared).into(), b"m", b"s"),
            Err(CryptoError::WrongKey {
                algorithm: Algorithm::Ed25519,
                name: Some("HOOK".to_owned())
            })
        );
        assert!(matches!(
            verify(Algorithm::HmacSha256, example.key.verifying(), b"m", b"s"),
            Err(CryptoError::WrongKey { .. })
        ));
    }

    #[test]
    fn an_ed25519_key_of_small_order_signed_nothing() {
        let identity = PublicKey::ed25519(&{
            let mut key = [0; 32];
            key[0] = 1;
            key
        })
        .unwrap();
        // `R = sB`, which a lenient verifier takes under this key for any
        // message.
        let signature = [
            0xb8, 0x62, 0x40, 0x9f, 0xb5, 0xc4, 0xc4, 0x12, 0x3d, 0xf2, 0xab, 0xf7, 0x46, 0x2b,
            0x88, 0xf0, 0x41, 0xad, 0x36, 0xdd, 0x68, 0x64, 0xce, 0x87, 0x2f, 0xd5, 0x47, 0x2b,
            0xe3, 0x63, 0xc5, 0xb1, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        assert_eq!(
            verify(Algorithm::Ed25519, (&identity).into(), b"m", &signature),
            Ok(false)
        );
    }
}

/// RSA over SHA-1, which a build checks where it opts in, with every other
/// family on for the keys it reads.
#[cfg(all(feature = "sha1", feature = "ecdsa", feature = "ed25519"))]
mod sha1 {
    use super::*;
    use crate::testing::{RFC7515_A2, base64};

    /// OpenSSL's RSASSA-PKCS1-v1_5 signature over SHA-1, by RFC 7515's key
    /// of appendix A.2, of [`MESSAGE`].
    const SIGNATURE: &str = "dXDIwjz6ehCK2AFYSpENZYZS8IJLyrvLla/A5lkFy0QYtpd6II/jTrOCaKd1D+XkBYt+bVtM\
        Y8M14OPs77W3ZzhJQqbdHS6G/qxOHPZ4ThxNWl9SgDGSkvI0Z3eKuCcHQUXGhu9GdMBPblV6isQMFX4AvIUJzfQC3B\
        tuO3GisjqfjTrGgbpYbTf21bTPGRYgDmFtoMGCZHrt8Re40VRxknpgDSSNu5+YzYLcPE7k902BwzsAp9gWa6xzsEVv4\
        OyGPprjx3Hj2rx3wM8wYbAcylwGOWSzNf9Di1KmbCtVp7u/zJ3KoHwT+HxkWQg28a31ts9KeqmIAw/PvSZTH1HjcA==";
    const MESSAGE: &[u8] = b"the message every algorithm signs here";

    #[test]
    fn a_signature_over_sha_1_holds_where_it_is_one_and_is_never_made() {
        let example = example(RFC7515_A2);
        let key = example.key.verifying();
        let signature = base64(SIGNATURE);
        let sha1 = Algorithm::RsaPkcs1Sha1;
        assert_eq!(verify(sha1, key, MESSAGE, &signature), Ok(true));
        assert_eq!(verify(sha1, key, b"another", &signature), Ok(false));
        assert_eq!(
            verify(Algorithm::RsaPkcs1Sha256, key, MESSAGE, &signature),
            Ok(false)
        );
        assert_eq!(
            verify(sha1, key, &example.input, &example.signature),
            Ok(false)
        );
        let short = lunarlight_crypto::PublicKey::rsa(&[0xc5; 128], &[1, 0, 1]).unwrap();
        assert_eq!(
            verify(sha1, (&short).into(), MESSAGE, &signature),
            Err(CryptoError::Refused { name: None })
        );
        let private = example.key.private().unwrap();
        assert_eq!(
            crate::testing::pure().signed(sha1, private.into(), MESSAGE),
            Err(CryptoError::Unsupported { algorithm: sha1 })
        );
    }
}

/// A build that does not opt in checks no signature over SHA-1.
#[cfg(not(feature = "sha1"))]
#[test]
fn a_signature_over_sha_1_is_not_checked_unless_a_build_opts_in() {
    let key = lunarlight_crypto::PublicKey::rsa(&[0xc5; 256], &[1, 0, 1]).unwrap();
    assert_eq!(
        verify(Algorithm::RsaPkcs1Sha1, (&key).into(), b"m", &[0; 256]),
        Err(CryptoError::Unsupported {
            algorithm: Algorithm::RsaPkcs1Sha1
        })
    );
}

/// ML-DSA, checked through the port as its own module checks it.
#[cfg(feature = "ml-dsa")]
mod ml_dsa {
    use lunarlight_crypto::{KeyKind, PublicKey};
    use serde_json::Value;

    use lunarlight_testkit::vectors::unhex;

    use super::*;

    #[test]
    fn a_signature_of_ml_dsa_holds_through_the_port_by_a_key_of_its_parameter_set() {
        let cases: Value =
            serde_json::from_str(include_str!("../../fixtures/ml-dsa.json")).unwrap();
        let made = cases
            .as_array()
            .unwrap()
            .iter()
            .filter(|case| case["from"] == "openssl");
        let sets = [
            (Algorithm::MlDsa44, KeyKind::MlDsa44),
            (Algorithm::MlDsa65, KeyKind::MlDsa65),
            (Algorithm::MlDsa87, KeyKind::MlDsa87),
        ];
        for (case, (algorithm, kind)) in made.zip(sets) {
            let bytes = |name: &str| unhex(case[name].as_str().unwrap()).unwrap();
            let key = PublicKey::ml_dsa(kind, &bytes("key")).unwrap();
            let (message, signature) = (bytes("message"), bytes("signature"));
            assert_eq!(
                verify(algorithm, (&key).into(), &message, &signature),
                Ok(true),
                "{algorithm}"
            );
            assert_eq!(
                verify(algorithm, (&key).into(), b"another", &signature),
                Ok(false),
                "{algorithm}"
            );
            let unmade = |message: &[u8]| {
                RustCrypto::verifying().verified_unmade(algorithm, &key, message, &signature)
            };
            assert_eq!(unmade(&message), Ok(true), "{algorithm}");
            assert_eq!(unmade(b"another"), Ok(false), "{algorithm}");
            let other = if algorithm == Algorithm::MlDsa44 {
                Algorithm::MlDsa65
            } else {
                Algorithm::MlDsa44
            };
            assert!(matches!(
                verify(other, (&key).into(), &message, &signature),
                Err(CryptoError::WrongKey { .. })
            ));
        }
    }
}

#[test]
fn an_algorithm_that_is_made_is_not_checked_as_one_never_made() {
    let key = lunarlight_crypto::PublicKey::ed25519(&[9; 32]).unwrap();
    let unmade =
        |algorithm| RustCrypto::verifying().verified_unmade(algorithm, &key, b"m", &[0; 64]);
    assert_eq!(
        unmade(Algorithm::Ed25519),
        Err(CryptoError::Unsupported {
            algorithm: Algorithm::Ed25519
        })
    );
    assert!(matches!(
        unmade(Algorithm::MlDsa44),
        Err(CryptoError::WrongKey { .. })
    ));
}

/// A build without ML-DSA checks none of its signatures.
#[cfg(not(feature = "ml-dsa"))]
#[test]
fn a_signature_of_ml_dsa_is_not_checked_without_its_feature() {
    let key = lunarlight_crypto::PublicKey::ml_dsa(lunarlight_crypto::KeyKind::MlDsa44, &[0; 1312])
        .unwrap();
    assert_eq!(
        verify(Algorithm::MlDsa44, (&key).into(), b"m", &[0; 2420]),
        Err(CryptoError::Unsupported {
            algorithm: Algorithm::MlDsa44
        })
    );
}

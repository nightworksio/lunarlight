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
    for (hash, algorithm) in [
        (Hash::Sha256, Algorithm::HmacSha256),
        (Hash::Sha384, Algorithm::HmacSha384),
        (Hash::Sha512, Algorithm::HmacSha512),
    ] {
        let key = SharedKey::new(Secret::new(vec![7; 20])).unwrap();
        let made = crate::signing::mac(hash, &[7; 20], b"m").unwrap();
        assert!(mac_holds(hash, &[7; 20], b"m", &made));
        assert!(!mac_holds(hash, &[8; 20], b"m", &made));
        assert!(!mac_holds(hash, &[7; 20], b"n", &made));
        assert!(!mac_holds(hash, &[7; 20], b"m", &made[..made.len() - 1]));
        assert_eq!(verify(algorithm, (&key).into(), b"m", &made), Ok(true));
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
        modulus[0] = 0xff >> ((8 - bits % 8) % 8);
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

//! What each implementation answers of its own: how it shows itself, the
//! one made to check signatures alone, a key the library does not take,
//! and a value it cannot seal for want of bytes for its nonce.

#[cfg(test)]
#[cfg(any(feature = "aws-lc", feature = "ring"))]
mod native {
    use lunarlight_crypto::{Algorithm, Jwk, Sealing, SharedKey, SigningKey, VerifyingKey};
    use lunarlight_rand::Undrawn;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::FakeRandom;

    /// A P-256 key whose private scalar, 1, is not the one its point is
    /// made of: it is read, and the library refuses it.
    const NOT_ITS_OWN: &str = r#"{"kty":"EC","crv":"P-256","x":"f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU","y":"x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0","d":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAE"}"#;

    fn key() -> SharedKey {
        SharedKey::new(Secret::new(b"lunarlight-native-key".to_vec())).unwrap()
    }

    /// Asserts what `native`, the implementation's type, answers of its own
    /// and shows itself as, `shown`.
    macro_rules! its_own {
        ($native:ident, $shown:literal) => {{
            let key = key();
            let signed = $native::new(FakeRandom::seeded(3))
                .signed(
                    Algorithm::HmacSha256,
                    SigningKey::Shared(&key),
                    b"a message",
                )
                .unwrap();
            let verifying = $native::verifying();
            let shared = VerifyingKey::Shared(&key);
            let holds = verifying.verified(Algorithm::HmacSha256, shared, b"a message", &signed);
            assert_eq!(holds, Ok(true));
            assert_eq!(format!("{verifying:?}"), concat!($shown, " { .. }"));
            let jwk = Jwk::read(NOT_ITS_OWN.as_bytes()).unwrap();
            let signing = jwk.signing().unwrap();
            let native = $native::new(FakeRandom::seeded(3));
            let refused = native.signed(Algorithm::EcdsaP256Sha256, signing, b"a message");
            assert_eq!(refused.unwrap_err().kind(), "refused");
            let SigningKey::Private(private) = signing else {
                panic!("an EC key is a private key");
            };
            assert_eq!(native.public_half(private).unwrap_err().kind(), "refused");
            let sealing = Sealing::new("a purpose", b"record 1");
            let unsealed = $native::new(Undrawn).sealed(&key, sealing, b"a value");
            assert_eq!(unsealed.unwrap_err().kind(), "unsealable");
        }};
    }

    #[cfg(feature = "ring")]
    #[test]
    fn ring_verifies_alone_shows_its_name_and_seals_nothing_with_no_nonce() {
        use lunarlight_crypto_native::Ring;
        its_own!(Ring, "Ring");
    }

    #[cfg(feature = "aws-lc")]
    #[test]
    fn aws_lc_verifies_alone_shows_its_name_and_seals_nothing_with_no_nonce() {
        use lunarlight_crypto_native::AwsLc;
        its_own!(AwsLc, "AwsLc");
    }
}

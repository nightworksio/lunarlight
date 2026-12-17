//! What each implementation answers of its own: how it shows itself, the
//! one made to check signatures alone, a key the library does not take,
//! a value it cannot seal for want of bytes for its nonce, and an Ed25519
//! key read from its seed as the crypto crate reads it, whichever way it
//! is written.

#[cfg(test)]
#[cfg(any(
    all(feature = "aws-lc", not(target_family = "wasm")),
    all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi"))
))]
mod native {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_crypto::{
        Algorithm, Jwk, PrivateKey, PublicKey, Sealing, SharedKey, SigningKey, VerifyingKey,
    };
    use lunarlight_rand::Undrawn;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::FakeRandom;

    /// A P-256 key whose private scalar, 1, is not the one its point is
    /// made of: it is read, and the library refuses it.
    const NOT_ITS_OWN: &str = r#"{"kty":"EC","crv":"P-256","x":"f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU","y":"x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0","d":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAE"}"#;

    /// RFC 8410's Ed25519 key, as version 1 writes it, with no public key.
    const RFC8410_PRIVATE: &str =
        include_str!("../../lunarlight-crypto/fixtures/rfc8410-private.b64");
    /// RFC 8410's Ed25519 key, as version 2 writes it: with attributes and
    /// its public key after them.
    const RFC8410_PRIVATE_V2: &str =
        include_str!("../../lunarlight-crypto/fixtures/rfc8410-private-v2.b64");
    /// RFC 8410's Ed25519 public key.
    const RFC8410_PUBLIC: &str =
        include_str!("../../lunarlight-crypto/fixtures/rfc8410-public.pem");

    /// The PKCS#8 key of `body`, base64 over lines.
    fn private(body: &str) -> PrivateKey {
        let der = STANDARD.decode(body.replace('\n', "")).unwrap();
        PrivateKey::from_pkcs8(Secret::new(der)).unwrap()
    }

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

    /// Asserts that `native` reads an Ed25519 key from its seed whichever
    /// way RFC 8410 writes it, and refuses one that carries a public key
    /// that is not its own.
    macro_rules! ed25519_read_alike {
        ($native:ident) => {{
            let native = $native::new(FakeRandom::seeded(3));
            let (v1, v2) = (private(RFC8410_PRIVATE), private(RFC8410_PRIVATE_V2));
            let signed = |key| native.signed(Algorithm::Ed25519, SigningKey::Private(key), b"m");
            assert_eq!(signed(&v2).unwrap(), signed(&v1).unwrap());
            let public = PublicKey::from_pem(RFC8410_PUBLIC).unwrap();
            assert_eq!(native.public_half(&v1).unwrap(), public);
            assert_eq!(native.public_half(&v2).unwrap(), public);

            let mut der = v2.pkcs8_der().expose().clone();
            if let Some(last) = der.last_mut() {
                *last ^= 1;
            }
            let other = PrivateKey::from_pkcs8(Secret::new(der)).unwrap();
            assert_eq!(signed(&other).unwrap_err().kind(), "refused");
            assert_eq!(native.public_half(&other).unwrap_err().kind(), "refused");
        }};
    }

    /// Asserts that `native` hands out the bytes the source it is made
    /// with draws, in their order, and fails where the source does.
    macro_rules! hands_out_drawn {
        ($native:ident) => {{
            use lunarlight_rand::Random;
            let native = $native::new(FakeRandom::of([1, 2, 3, 4, 5]));
            let mut drawn = [0; 2];
            assert_eq!(native.fill(&mut drawn), Ok(()));
            assert_eq!(drawn, [1, 2]);
            assert_eq!(native.bytes(3), Ok(vec![3, 4, 5]));
            assert_eq!(native.bytes(1).unwrap_err().kind(), "unavailable");
            let source: &dyn Random = &native;
            assert_eq!(source.bytes(0), Ok(Vec::new()));
        }};
    }

    /// Asserts that `native` makes an ECDSA signature on a curve over the
    /// curve's own hash itself, with a nonce drawn for each, and has one
    /// over the other curve's hash made where the nonce is worked out of the
    /// key and the message, as RFC 6979 works it out.
    macro_rules! ecdsa_made_where {
        ($native:ident) => {{
            use lunarlight_crypto::{Curve, KeyKind};
            let native = $native::new(FakeRandom::seeded(3));
            let pairs = [
                (
                    Curve::P256,
                    Algorithm::EcdsaP256Sha256,
                    Algorithm::EcdsaP256Sha384,
                ),
                (
                    Curve::P384,
                    Algorithm::EcdsaP384Sha384,
                    Algorithm::EcdsaP384Sha256,
                ),
            ];
            for (curve, own, other) in pairs {
                let key = native.drawn(KeyKind::Ec(curve)).unwrap();
                let signed = |algorithm| {
                    native
                        .signed(algorithm, SigningKey::Private(&key), b"m")
                        .unwrap()
                };
                assert_ne!(signed(own), signed(own), "{own:?}");
                assert_eq!(signed(other), signed(other), "{other:?}");
            }
        }};
    }

    #[cfg(all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi")))]
    #[test]
    fn ring_makes_ecdsa_over_a_curves_own_hash_itself() {
        use lunarlight_crypto_native::Ring;
        ecdsa_made_where!(Ring);
    }

    #[cfg(all(feature = "aws-lc", not(target_family = "wasm")))]
    #[test]
    fn aws_lc_makes_ecdsa_over_a_curves_own_hash_itself() {
        use lunarlight_crypto_native::AwsLc;
        ecdsa_made_where!(AwsLc);
    }

    #[cfg(all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi")))]
    #[test]
    fn ring_reads_an_ed25519_key_from_its_seed_as_the_crypto_crate_does() {
        use lunarlight_crypto_native::Ring;
        ed25519_read_alike!(Ring);
    }

    #[cfg(all(feature = "aws-lc", not(target_family = "wasm")))]
    #[test]
    fn aws_lc_reads_an_ed25519_key_from_its_seed_as_the_crypto_crate_does() {
        use lunarlight_crypto_native::AwsLc;
        ed25519_read_alike!(AwsLc);
    }

    #[cfg(all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi")))]
    #[test]
    fn ring_verifies_alone_shows_its_name_and_seals_nothing_with_no_nonce() {
        use lunarlight_crypto_native::Ring;
        its_own!(Ring, "Ring");
    }

    #[cfg(all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi")))]
    #[test]
    fn ring_hands_out_the_bytes_its_source_draws() {
        use lunarlight_crypto_native::Ring;
        hands_out_drawn!(Ring);
    }

    #[cfg(all(feature = "aws-lc", not(target_family = "wasm")))]
    #[test]
    fn aws_lc_hands_out_the_bytes_its_source_draws() {
        use lunarlight_crypto_native::AwsLc;
        hands_out_drawn!(AwsLc);
    }

    #[cfg(all(feature = "aws-lc", not(target_family = "wasm")))]
    #[test]
    fn aws_lc_verifies_alone_shows_its_name_and_seals_nothing_with_no_nonce() {
        use lunarlight_crypto_native::AwsLc;
        its_own!(AwsLc, "AwsLc");
    }
}

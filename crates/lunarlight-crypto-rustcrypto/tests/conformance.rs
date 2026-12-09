//! The implementation passes the suites every implementation of the crypto
//! ports passes, each run twice, so a second run over what a first drew
//! passes as well.
//!
//! Each suite runs where the features of what it checks are on: signing
//! signs with RSA, ECDSA and Ed25519 beside HMAC, and each port of sealing
//! and agreeing is carried out by a feature of its own.

#[cfg(all(
    test,
    any(
        all(feature = "rsa", feature = "ecdsa", feature = "ed25519"),
        feature = "seal",
        feature = "sealed-box",
        feature = "ecdh",
    )
))]
mod conformance {
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_testkit::FakeRandom;

    /// The implementation the suites run against, drawing from a seed.
    fn crypto() -> RustCrypto<FakeRandom> {
        RustCrypto::new(FakeRandom::seeded(7))
    }

    /// Asserts that `suite` passes against one implementation twice.
    macro_rules! twice {
        ($suite:ident) => {{
            let (crypto, suite) = (crypto(), lunarlight_testkit::conformance::$suite());
            for _ in 0..2 {
                let ran = lunarlight_testkit::answered(suite.run(&crypto));
                assert_eq!(ran.unwrap(), Ok(()));
            }
        }};
    }

    #[cfg(all(feature = "rsa", feature = "ecdsa", feature = "ed25519"))]
    #[test]
    fn it_signs_and_verifies_as_every_implementation_does() {
        twice!(signing_conformance);
    }

    #[cfg(feature = "seal")]
    #[test]
    fn it_seals_as_every_implementation_does() {
        twice!(sealer_conformance);
    }

    #[cfg(feature = "sealed-box")]
    #[test]
    fn it_seals_a_box_as_every_implementation_does() {
        twice!(box_sealer_conformance);
    }

    #[cfg(feature = "ecdh")]
    #[test]
    fn it_agrees_a_secret_as_every_implementation_does() {
        twice!(key_agreement_conformance);
    }

    #[cfg(feature = "push")]
    #[test]
    fn it_seals_a_push_message_as_every_implementation_does() {
        twice!(push_sealer_conformance);
    }
}

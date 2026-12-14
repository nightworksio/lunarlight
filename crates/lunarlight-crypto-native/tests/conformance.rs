//! Each implementation passes the suites every implementation of the
//! crypto ports passes, signing with RSA, ECDSA and Ed25519 beside HMAC and
//! sealing with each cipher, each suite run twice, so a second run over
//! what a first drew passes as well.

#[cfg(test)]
#[cfg(any(feature = "aws-lc", feature = "ring"))]
mod conformance {
    use lunarlight_testkit::FakeRandom;

    /// Asserts that `suite` passes against `crypto` twice.
    macro_rules! twice {
        ($crypto:expr, $suite:ident) => {{
            let (crypto, suite) = ($crypto, lunarlight_testkit::conformance::$suite());
            for _ in 0..2 {
                let ran = lunarlight_testkit::answered(suite.run(&crypto));
                assert_eq!(ran.unwrap(), Ok(()));
            }
        }};
    }

    #[cfg(feature = "ring")]
    #[test]
    fn ring_signs_verifies_and_seals_as_every_implementation_does() {
        use lunarlight_crypto_native::Ring;
        twice!(Ring::new(FakeRandom::seeded(7)), signing_conformance);
        twice!(Ring::new(FakeRandom::seeded(7)), sealer_conformance);
    }

    #[cfg(feature = "aws-lc")]
    #[test]
    fn aws_lc_signs_verifies_and_seals_as_every_implementation_does() {
        use lunarlight_crypto_native::AwsLc;
        twice!(AwsLc::new(FakeRandom::seeded(7)), signing_conformance);
        twice!(AwsLc::new(FakeRandom::seeded(7)), sealer_conformance);
    }
}

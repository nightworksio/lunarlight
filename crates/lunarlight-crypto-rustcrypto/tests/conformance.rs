//! The implementation passes the suites every implementation of the crypto
//! ports passes, each run twice, so a second run over what a first drew
//! passes as well.

#[cfg(test)]
mod conformance {
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_testkit::conformance::{
        box_sealer_conformance, key_agreement_conformance, push_sealer_conformance,
        sealer_conformance, signing_conformance,
    };
    use lunarlight_testkit::{FakeRandom, answered};

    #[test]
    fn it_passes_every_suite_again_and_again() {
        let crypto = RustCrypto::new(FakeRandom::seeded(7));
        for _ in 0..2 {
            assert_eq!(
                answered(signing_conformance().run(&crypto)).unwrap(),
                Ok(())
            );
            assert_eq!(answered(sealer_conformance().run(&crypto)).unwrap(), Ok(()));
            assert_eq!(
                answered(box_sealer_conformance().run(&crypto)).unwrap(),
                Ok(())
            );
            assert_eq!(
                answered(key_agreement_conformance().run(&crypto)).unwrap(),
                Ok(())
            );
            assert_eq!(
                answered(push_sealer_conformance().run(&crypto)).unwrap(),
                Ok(())
            );
        }
    }
}

/// The tables of what signs with a private key, which every family of algorithms is on for.
#[cfg(all(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
mod asymmetric {
    use lunarlight_crypto::Curve;

    use super::super::*;

    #[test]
    fn every_algorithm_is_in_one_table_and_no_other() {
        for algorithm in Algorithm::ALL {
            assert_eq!(
                hmac(algorithm).is_some(),
                algorithm.key() == KeyKind::Shared,
                "{algorithm}"
            );
            // An algorithm that signs is carried out by a scheme, and one
            // that is checked and never made is not.
            assert_eq!(
                scheme(algorithm).is_some(),
                algorithm.signs() && hmac(algorithm).is_none(),
                "{algorithm}"
            );
        }
        let signing = Algorithm::ALL.iter().filter(|algorithm| algorithm.signs());
        assert_eq!(HMACS.len() + SCHEMES.len(), signing.count());
    }

    #[test]
    fn each_algorithm_is_carried_out_with_the_hash_and_padding_it_names() {
        use lunarlight_crypto::Hash as Mac;
        assert_eq!(hmac(Algorithm::HmacSha256), Some(Mac::Sha256));
        assert_eq!(hmac(Algorithm::HmacSha384), Some(Mac::Sha384));
        assert_eq!(hmac(Algorithm::HmacSha512), Some(Mac::Sha512));
        let rsa = |algorithm| scheme(algorithm).unwrap();
        assert_eq!(
            rsa(Algorithm::RsaPkcs1Sha256),
            Scheme::Rsa(Padding::Pkcs1, Hash::Sha256)
        );
        assert_eq!(
            rsa(Algorithm::RsaPkcs1Sha384),
            Scheme::Rsa(Padding::Pkcs1, Hash::Sha384)
        );
        assert_eq!(
            rsa(Algorithm::RsaPkcs1Sha512),
            Scheme::Rsa(Padding::Pkcs1, Hash::Sha512)
        );
        assert_eq!(
            rsa(Algorithm::RsaPssSha256),
            Scheme::Rsa(Padding::Pss, Hash::Sha256)
        );
        assert_eq!(
            rsa(Algorithm::RsaPssSha384),
            Scheme::Rsa(Padding::Pss, Hash::Sha384)
        );
        assert_eq!(
            rsa(Algorithm::RsaPssSha512),
            Scheme::Rsa(Padding::Pss, Hash::Sha512)
        );
        let ecdsa = [
            (Algorithm::EcdsaP256Sha256, Scheme::EcdsaP256(Hash::Sha256)),
            (Algorithm::EcdsaP256Sha384, Scheme::EcdsaP256(Hash::Sha384)),
            (Algorithm::EcdsaP384Sha256, Scheme::EcdsaP384(Hash::Sha256)),
            (Algorithm::EcdsaP384Sha384, Scheme::EcdsaP384(Hash::Sha384)),
        ];
        for (algorithm, carried) in ecdsa {
            assert_eq!(scheme(algorithm), Some(carried), "{algorithm}");
        }
        assert_eq!(scheme(Algorithm::Ed25519), Some(Scheme::Ed25519));
    }

    #[test]
    fn a_key_is_read_by_a_scheme_of_its_kind() {
        assert!(matches!(reading(KeyKind::Rsa), Some(Scheme::Rsa(..))));
        assert!(matches!(
            reading(KeyKind::Ec(Curve::P256)),
            Some(Scheme::EcdsaP256(_))
        ));
        assert!(matches!(
            reading(KeyKind::Ec(Curve::P384)),
            Some(Scheme::EcdsaP384(_))
        ));
        assert_eq!(reading(KeyKind::MlDsa44), None);
        assert_eq!(reading(KeyKind::Ed25519), Some(Scheme::Ed25519));
        assert_eq!(reading(KeyKind::Shared), None);
    }

    #[test]
    fn the_numbers_of_a_key_are_those_of_its_kind_alone() {
        let rsa = PublicKey::rsa(&[0xc5], &[3]).unwrap();
        let point = [[4].as_slice(), &[1; 64]].concat();
        let ec = PublicKey::ec(Curve::P256, &point).unwrap();
        let ed = PublicKey::ed25519(&[9; 32]).unwrap();
        assert_eq!(rsa_numbers(&rsa), Some((&[0xc5][..], &[3][..])));
        assert_eq!(rsa_numbers(&ec), None);
        assert_eq!(self::point(&ec), Some(&point[..]));
        assert_eq!(self::point(&ed), None);
        assert_eq!(ed25519(&ed), Some(&[9; 32]));
        assert_eq!(ed25519(&rsa), None);
    }
}

/// The table of what is checked and never made, with every family that
/// fills it on.
#[cfg(all(feature = "ml-dsa", feature = "sha1"))]
mod checked {
    use super::super::*;

    #[test]
    fn every_algorithm_that_is_checked_and_never_made_has_its_check() {
        for algorithm in Algorithm::ALL {
            assert_eq!(
                check(algorithm).is_some(),
                !algorithm.signs(),
                "{algorithm}"
            );
        }
        assert_eq!(check(Algorithm::RsaPkcs1Sha1), Some(Check::RsaSha1));
        assert_eq!(check(Algorithm::MlDsa87), Some(Check::MlDsa));
    }

    #[test]
    fn the_bytes_of_an_ml_dsa_key_are_those_of_its_kind_alone() {
        let key = PublicKey::ml_dsa(KeyKind::MlDsa44, &[5; 1312]).unwrap();
        assert_eq!(ml_dsa(&key), Some((KeyKind::MlDsa44, &[5; 1312][..])));
        let ed = PublicKey::ed25519(&[9; 32]).unwrap();
        assert_eq!(ml_dsa(&ed), None);
    }
}

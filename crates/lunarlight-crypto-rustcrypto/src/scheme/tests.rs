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
            assert_ne!(
                hmac(algorithm).is_some(),
                scheme(algorithm).is_some(),
                "{algorithm}"
            );
        }
        assert_eq!(HMACS.len() + SCHEMES.len(), Algorithm::ALL.len());
    }

    #[test]
    fn each_algorithm_is_carried_out_with_the_hash_and_padding_it_names() {
        assert_eq!(hmac(Algorithm::HmacSha256), Some(Hash::Sha256));
        assert_eq!(hmac(Algorithm::HmacSha384), Some(Hash::Sha384));
        assert_eq!(hmac(Algorithm::HmacSha512), Some(Hash::Sha512));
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
        assert_eq!(scheme(Algorithm::EcdsaP256Sha256), Some(Scheme::EcdsaP256));
        assert_eq!(scheme(Algorithm::EcdsaP384Sha384), Some(Scheme::EcdsaP384));
        assert_eq!(scheme(Algorithm::Ed25519), Some(Scheme::Ed25519));
    }

    #[test]
    fn a_key_is_read_by_a_scheme_of_its_kind() {
        assert!(matches!(reading(KeyKind::Rsa), Some(Scheme::Rsa(..))));
        assert_eq!(reading(KeyKind::Ec(Curve::P256)), Some(Scheme::EcdsaP256));
        assert_eq!(reading(KeyKind::Ec(Curve::P384)), Some(Scheme::EcdsaP384));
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

use super::*;

#[test]
fn every_algorithm_webcrypto_carries_has_its_scheme() {
    let schemes = [
        (Algorithm::HmacSha256, Scheme::Hmac(Hash::Sha256)),
        (Algorithm::HmacSha384, Scheme::Hmac(Hash::Sha384)),
        (Algorithm::HmacSha512, Scheme::Hmac(Hash::Sha512)),
        (Algorithm::RsaPkcs1Sha256, Scheme::Pkcs1(Hash::Sha256)),
        (Algorithm::RsaPkcs1Sha384, Scheme::Pkcs1(Hash::Sha384)),
        (Algorithm::RsaPkcs1Sha512, Scheme::Pkcs1(Hash::Sha512)),
        (Algorithm::RsaPssSha256, Scheme::Pss(Hash::Sha256)),
        (Algorithm::RsaPssSha384, Scheme::Pss(Hash::Sha384)),
        (Algorithm::RsaPssSha512, Scheme::Pss(Hash::Sha512)),
        (
            Algorithm::EcdsaP256Sha256,
            Scheme::Ecdsa(Curve::P256, Hash::Sha256),
        ),
        (
            Algorithm::EcdsaP256Sha384,
            Scheme::Ecdsa(Curve::P256, Hash::Sha384),
        ),
        (
            Algorithm::EcdsaP384Sha256,
            Scheme::Ecdsa(Curve::P384, Hash::Sha256),
        ),
        (
            Algorithm::EcdsaP384Sha384,
            Scheme::Ecdsa(Curve::P384, Hash::Sha384),
        ),
        (Algorithm::Ed25519, Scheme::Ed25519),
    ];
    for (algorithm, scheme) in schemes {
        assert_eq!(Scheme::of(algorithm), Some(scheme), "{algorithm}");
    }
    assert_eq!(Scheme::of(Algorithm::MlDsa44), None);
    let sha1 = cfg!(feature = "sha1").then_some(Scheme::Pkcs1(Hash::Sha1));
    assert_eq!(Scheme::of(Algorithm::RsaPkcs1Sha1), sha1);
}

#[test]
fn a_private_key_s_half_is_read_under_a_scheme_of_its_kind() {
    assert_eq!(
        Scheme::reading(KeyKind::Rsa),
        Some(Scheme::Pkcs1(Hash::Sha256))
    );
    assert_eq!(
        Scheme::reading(KeyKind::Ec(Curve::P384)),
        Some(Scheme::Ecdsa(Curve::P384, Hash::Sha256))
    );
    assert_eq!(Scheme::reading(KeyKind::Ed25519), Some(Scheme::Ed25519));
    assert_eq!(Scheme::reading(KeyKind::MlDsa44), None);
}

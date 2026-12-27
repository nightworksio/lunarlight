use super::*;

#[test]
fn a_key_signs_under_the_algorithm_of_its_kind_and_the_hash() {
    use Algorithm::{
        EcdsaP256Sha256, EcdsaP256Sha384, EcdsaP384Sha256, EcdsaP384Sha384, Ed25519,
        RsaPkcs1Sha256, RsaPkcs1Sha384, RsaPkcs1Sha512,
    };
    let p256 = KeyKind::Ec(Curve::P256);
    let p384 = KeyKind::Ec(Curve::P384);
    for (kind, hash, expected) in [
        (p256, Hash::Sha256, Some(EcdsaP256Sha256)),
        (p256, Hash::Sha384, Some(EcdsaP256Sha384)),
        (p256, Hash::Sha512, None),
        (p384, Hash::Sha256, Some(EcdsaP384Sha256)),
        (p384, Hash::Sha384, Some(EcdsaP384Sha384)),
        (KeyKind::Rsa, Hash::Sha256, Some(RsaPkcs1Sha256)),
        (KeyKind::Rsa, Hash::Sha384, Some(RsaPkcs1Sha384)),
        (KeyKind::Rsa, Hash::Sha512, Some(RsaPkcs1Sha512)),
        (KeyKind::Rsa, Hash::Sha1, None),
        (KeyKind::Ed25519, Hash::Sha512, Some(Ed25519)),
        (KeyKind::MlDsa44, Hash::Sha256, None),
    ] {
        assert_eq!(algorithm(kind, hash), expected, "{kind:?} {hash:?}");
    }
}

#[test]
fn a_signature_that_is_no_der_does_not_hold() {
    use lunarlight_testkit::answered;

    use crate::TrustedRoot;
    use crate::testing::{ROOT, verifier};

    let root = TrustedRoot::from_json(ROOT.as_bytes()).unwrap();
    let mut keys = root.certificate_logs.iter().map(|log| &log.key);
    let key = keys.find(|key| key.kind() == KeyKind::Ec(Curve::P256));
    let (verifier, key) = (verifier(), key.unwrap());
    // As long as `r` and `s` are at the length of the curve.
    let asked = holds(&verifier, key, Hash::Sha256, b"message", &[7; 64]);
    assert!(!answered(asked).unwrap().unwrap());
}

#[test]
fn only_p384_signs_over_another_hash_than_sha256() {
    assert_eq!(hash_for(KeyKind::Ec(Curve::P384)), Hash::Sha384);
    assert_eq!(hash_for(KeyKind::Ec(Curve::P256)), Hash::Sha256);
    assert_eq!(hash_for(KeyKind::Rsa), Hash::Sha256);
    assert_eq!(hash_for(KeyKind::Ed25519), Hash::Sha256);
}

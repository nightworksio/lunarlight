use super::*;

#[test]
fn every_algorithm_jws_names_is_named_as_it_names_it_and_read_back_by_that_name() {
    let names: Vec<(Algorithm, &str)> = Algorithm::ALL
        .into_iter()
        .filter_map(|algorithm| algorithm.jws().map(|name| (algorithm, name)))
        .collect();
    assert_eq!(
        names.iter().map(|(_, name)| *name).collect::<Vec<_>>(),
        [
            "HS256", "HS384", "HS512", "RS256", "RS384", "RS512", "PS256", "PS384", "PS512",
            "ES256", "ES384", "EdDSA"
        ]
    );
    for (algorithm, name) in names {
        assert_eq!(Algorithm::from_jws(name), Some(algorithm));
        assert_eq!(algorithm.to_string(), name);
    }
}

#[test]
fn an_algorithm_jws_does_not_name_is_shown_by_the_name_cose_gives_it_or_as_the_ecdsa_it_is() {
    let unnamed: Vec<(Algorithm, String)> = Algorithm::ALL
        .into_iter()
        .filter(|algorithm| algorithm.jws().is_none())
        .map(|algorithm| (algorithm, algorithm.to_string()))
        .collect();
    assert_eq!(
        unnamed,
        [
            (Algorithm::RsaPkcs1Sha1, "RS1".to_owned()),
            (Algorithm::EcdsaP256Sha384, "ES384 on P-256".to_owned()),
            (Algorithm::EcdsaP384Sha256, "ES256 on P-384".to_owned()),
            (Algorithm::MlDsa44, "ML-DSA-44".to_owned()),
            (Algorithm::MlDsa65, "ML-DSA-65".to_owned()),
            (Algorithm::MlDsa87, "ML-DSA-87".to_owned()),
        ]
    );
    for (_, shown) in unnamed {
        assert_eq!(Algorithm::from_jws(&shown), None, "{shown}");
    }
}

#[test]
fn ed25519_is_read_by_the_name_rfc_9864_gives_it_too() {
    assert_eq!(Algorithm::from_jws("Ed25519"), Some(Algorithm::Ed25519));
    assert_eq!(Algorithm::Ed25519.jws(), Some("EdDSA"));
}

#[test]
fn a_jws_name_is_compared_as_it_is_written() {
    for name in [
        "hs256",
        "RS 256",
        "none",
        "",
        "ES512",
        "ed25519",
        "RS1",
        "ML-DSA-44",
    ] {
        assert_eq!(Algorithm::from_jws(name), None, "{name}");
    }
}

#[test]
fn the_algorithms_cose_registers_are_numbered_as_it_numbers_them() {
    let numbered: Vec<(Algorithm, i64)> = Algorithm::ALL
        .into_iter()
        .filter_map(|algorithm| algorithm.cose().map(|number| (algorithm, number)))
        .collect();
    assert_eq!(
        numbered,
        [
            (Algorithm::HmacSha256, 5),
            (Algorithm::HmacSha384, 6),
            (Algorithm::HmacSha512, 7),
            (Algorithm::RsaPkcs1Sha256, -257),
            (Algorithm::RsaPkcs1Sha384, -258),
            (Algorithm::RsaPkcs1Sha512, -259),
            (Algorithm::RsaPkcs1Sha1, -65535),
            (Algorithm::RsaPssSha256, -37),
            (Algorithm::RsaPssSha384, -38),
            (Algorithm::RsaPssSha512, -39),
            (Algorithm::EcdsaP256Sha256, -7),
            (Algorithm::EcdsaP384Sha384, -35),
            (Algorithm::Ed25519, -8),
            (Algorithm::MlDsa44, -48),
            (Algorithm::MlDsa65, -49),
            (Algorithm::MlDsa87, -50),
        ]
    );
    for (algorithm, number) in numbered {
        assert_eq!(Algorithm::from_cose(number), Some(algorithm));
    }
}

#[test]
fn the_numbers_rfc_9864_gives_an_algorithm_by_its_curve_are_read_too() {
    assert_eq!(Algorithm::from_cose(-9), Some(Algorithm::EcdsaP256Sha256));
    assert_eq!(Algorithm::from_cose(-51), Some(Algorithm::EcdsaP384Sha384));
    assert_eq!(Algorithm::from_cose(-19), Some(Algorithm::Ed25519));
    for number in [
        0,
        -1,
        -36,
        -47,
        -52,
        -53,
        -260,
        -65534,
        -65536,
        1,
        4,
        8,
        i64::MIN,
    ] {
        assert_eq!(Algorithm::from_cose(number), None, "{number}");
    }
}

#[test]
fn sha_1_and_ml_dsa_are_checked_and_never_made() {
    let checked: Vec<Algorithm> = Algorithm::ALL
        .into_iter()
        .filter(|algorithm| !algorithm.signs())
        .collect();
    assert_eq!(
        checked,
        [
            Algorithm::RsaPkcs1Sha1,
            Algorithm::MlDsa44,
            Algorithm::MlDsa65,
            Algorithm::MlDsa87
        ]
    );
}

#[test]
fn the_algorithms_rfc_9421_registers_are_named_as_it_names_them() {
    let named: Vec<(Algorithm, &str)> = Algorithm::ALL
        .into_iter()
        .filter_map(|algorithm| algorithm.http().map(|name| (algorithm, name)))
        .collect();
    assert_eq!(
        named,
        [
            (Algorithm::HmacSha256, "hmac-sha256"),
            (Algorithm::RsaPkcs1Sha256, "rsa-v1_5-sha256"),
            (Algorithm::RsaPssSha512, "rsa-pss-sha512"),
            (Algorithm::EcdsaP256Sha256, "ecdsa-p256-sha256"),
            (Algorithm::EcdsaP384Sha384, "ecdsa-p384-sha384"),
            (Algorithm::Ed25519, "ed25519"),
        ]
    );
    for (algorithm, name) in named {
        assert_eq!(Algorithm::from_http(name), Some(algorithm));
    }
    for name in ["rsa-sha256", "hs2019", "HMAC-SHA256", "", "ecdsa-sha256"] {
        assert_eq!(Algorithm::from_http(name), None, "{name}");
    }
}

#[test]
fn each_algorithm_takes_one_kind_of_key() {
    let kinds: Vec<KeyKind> = Algorithm::ALL
        .iter()
        .map(|algorithm| algorithm.key())
        .collect();
    assert_eq!(
        kinds,
        [
            KeyKind::Shared,
            KeyKind::Shared,
            KeyKind::Shared,
            KeyKind::Rsa,
            KeyKind::Rsa,
            KeyKind::Rsa,
            KeyKind::Rsa,
            KeyKind::Rsa,
            KeyKind::Rsa,
            KeyKind::Rsa,
            KeyKind::Ec(Curve::P256),
            KeyKind::Ec(Curve::P256),
            KeyKind::Ec(Curve::P384),
            KeyKind::Ec(Curve::P384),
            KeyKind::Ed25519,
            KeyKind::MlDsa44,
            KeyKind::MlDsa65,
            KeyKind::MlDsa87,
        ]
    );
    assert!(Algorithm::EcdsaP384Sha256.fits(KeyKind::Ec(Curve::P384)));
    assert!(!Algorithm::MlDsa44.fits(KeyKind::MlDsa65));
    assert!(Algorithm::EcdsaP256Sha256.fits(KeyKind::Ec(Curve::P256)));
    assert!(!Algorithm::EcdsaP256Sha256.fits(KeyKind::Ec(Curve::P384)));
    assert!(!Algorithm::HmacSha256.fits(KeyKind::Rsa));
    assert!(Algorithm::RsaPssSha256.fits(KeyKind::Rsa));
}

#[test]
fn a_curve_is_named_as_a_jwk_names_it_and_knows_its_length() {
    assert_eq!((Curve::P256.jwk(), Curve::P256.length()), ("P-256", 32));
    assert_eq!((Curve::P384.jwk(), Curve::P384.length()), ("P-384", 48));
    assert_eq!(Curve::from_jwk("P-256"), Some(Curve::P256));
    assert_eq!(Curve::from_jwk("P-384"), Some(Curve::P384));
    assert_eq!(Curve::from_jwk("P-521"), None);
    assert_eq!(Curve::from_jwk("p-256"), None);
}

#[test]
fn a_kind_of_key_reads_as_what_to_give() {
    assert_eq!(KeyKind::Shared.to_string(), "a shared secret");
    assert_eq!(KeyKind::Rsa.to_string(), "an RSA key");
    assert_eq!(KeyKind::Ec(Curve::P384).to_string(), "an EC key on P-384");
    assert_eq!(KeyKind::Ed25519.to_string(), "an Ed25519 key");
    assert_eq!(KeyKind::MlDsa44.to_string(), "an ML-DSA-44 key");
    assert_eq!(KeyKind::MlDsa65.to_string(), "an ML-DSA-65 key");
    assert_eq!(KeyKind::MlDsa87.to_string(), "an ML-DSA-87 key");
    assert_eq!(
        [
            KeyKind::Shared,
            KeyKind::Rsa,
            KeyKind::Ec(Curve::P256),
            KeyKind::Ec(Curve::P384),
            KeyKind::Ed25519,
            KeyKind::MlDsa44,
            KeyKind::MlDsa65,
            KeyKind::MlDsa87,
        ]
        .map(KeyKind::name),
        [
            "shared",
            "rsa",
            "ec_p256",
            "ec_p384",
            "ed25519",
            "ml_dsa_44",
            "ml_dsa_65",
            "ml_dsa_87"
        ]
    );
}

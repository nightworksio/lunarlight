use super::*;

#[test]
fn every_algorithm_is_named_as_jws_names_it_and_read_back_by_that_name() {
    let names: Vec<&str> = Algorithm::ALL
        .iter()
        .map(|algorithm| algorithm.jws())
        .collect();
    assert_eq!(
        names,
        [
            "HS256", "HS384", "HS512", "RS256", "RS384", "RS512", "PS256", "PS384", "PS512",
            "ES256", "ES384", "EdDSA"
        ]
    );
    for algorithm in Algorithm::ALL {
        assert_eq!(Algorithm::from_jws(algorithm.jws()), Some(algorithm));
        assert_eq!(algorithm.to_string(), algorithm.jws());
    }
}

#[test]
fn ed25519_is_read_by_the_name_rfc_9864_gives_it_too() {
    assert_eq!(Algorithm::from_jws("Ed25519"), Some(Algorithm::Ed25519));
    assert_eq!(Algorithm::Ed25519.jws(), "EdDSA");
}

#[test]
fn a_jws_name_is_compared_as_it_is_written() {
    for name in ["hs256", "RS 256", "none", "", "ES512", "ed25519"] {
        assert_eq!(Algorithm::from_jws(name), None, "{name}");
    }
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
            KeyKind::Ec(Curve::P256),
            KeyKind::Ec(Curve::P384),
            KeyKind::Ed25519,
        ]
    );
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
    assert_eq!(
        [
            KeyKind::Shared,
            KeyKind::Rsa,
            KeyKind::Ec(Curve::P256),
            KeyKind::Ec(Curve::P384),
            KeyKind::Ed25519,
        ]
        .map(KeyKind::name),
        ["shared", "rsa", "ec_p256", "ec_p384", "ed25519"]
    );
}

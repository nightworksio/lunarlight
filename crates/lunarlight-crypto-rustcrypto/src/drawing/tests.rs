// The keys drawn are of the families the default features turn on.
#![cfg(all(feature = "ecdsa", feature = "ed25519"))]

use std::error::Error as _;

use lunarlight_crypto::{Algorithm, Curve, SigningKey, VerifyingKey};
use lunarlight_testkit::FakeRandom;
use lunarlight_testkit::vectors::unhex;

use super::*;

/// The order of P-256, which is no scalar of it.
const P256_ORDER: &str = "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632551";

/// The order of P-384.
const P384_ORDER: &str = "ffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf\
                          581a0db248b0a77aecec196accc52973";

/// RFC 6979's private key on P-256, of appendix A.2.5.
const P256_KEY: &str = "c9afa9d845ba75166b5c215767b1d6934e50c3db36e89b127b8a622b120f6721";

/// RFC 6979's private key on P-384, of appendix A.2.6.
const P384_KEY: &str = "6b9d3dad2e1b8c1c05b19875b6659f4de23c3b667bf297ba9aa47740787137d8\
                        96d5724e4c70a825f872c9ea60d2edf5";

/// RFC 8032's first seed, which RFC 8037's key is too.
const SEED: &str = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";

/// An implementation that draws the bytes `drawn` writes in hex, one after
/// another, and nothing after.
fn drawing(drawn: &[&str]) -> RustCrypto<FakeRandom> {
    let bytes: Vec<u8> = drawn.iter().flat_map(|hex| unhex(hex).unwrap()).collect();
    RustCrypto::new(FakeRandom::of(bytes))
}

/// How many bytes `crypto` had left to draw, each drawn now.
fn left(crypto: &RustCrypto<FakeRandom>) -> usize {
    std::iter::from_fn(|| crypto.random().bytes(1).ok()).count()
}

/// Whether `key` signs a message under `algorithm` that its public half
/// then checks, and checks no other.
fn signs(crypto: &RustCrypto<FakeRandom>, key: &PrivateKey, algorithm: Algorithm) -> bool {
    let public = crypto.public_half(key).unwrap();
    let message = b"a message a key drawn signs";
    let signature = crypto
        .signed(algorithm, SigningKey::Private(key), message)
        .unwrap();
    let holds = |message: &[u8]| {
        crypto
            .verified(
                algorithm,
                VerifyingKey::Public(&public),
                message,
                &signature,
            )
            .unwrap()
    };
    holds(message) && !holds(b"another message")
}

#[cfg(feature = "rsa")]
#[test]
fn a_key_drawn_is_the_key_its_bytes_are_as_a_jwk_holds_it() {
    use crate::testing::{RFC8037, example, rfc6979};
    let pkcs8 = |key: &PrivateKey| key.pkcs8_der().expose().clone();
    for (kind, drawn, jwk) in [
        (KeyKind::Ec(Curve::P256), P256_KEY, rfc6979(false)),
        (KeyKind::Ec(Curve::P384), P384_KEY, rfc6979(true)),
        (KeyKind::Ed25519, SEED, example(RFC8037).key),
    ] {
        let key = drawing(&[drawn]).drawn(kind).unwrap();
        assert_eq!(pkcs8(&key), pkcs8(jwk.private().unwrap()), "{kind}");
        assert_eq!((key.kind(), key.name()), (kind, None));
    }
}

#[test]
fn a_key_on_a_curve_is_written_with_its_point_as_openssl_writes_it() {
    let key = drawing(&[P256_KEY])
        .drawn(KeyKind::Ec(Curve::P256))
        .unwrap();
    let written = unhex(&format!(
        "308187020100301306072a8648ce3d020106082a8648ce3d030107046d306b0201010420{P256_KEY}\
         a1440342000460fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb6\
         7903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299"
    ))
    .unwrap();
    assert_eq!(*key.pkcs8_der().expose(), written);
}

#[test]
fn an_ed25519_key_is_its_seed_alone_as_openssl_writes_it() {
    let key = drawing(&[SEED]).drawn(KeyKind::Ed25519).unwrap();
    let written = unhex(&format!("302e020100300506032b657004220420{SEED}")).unwrap();
    assert_eq!(*key.pkcs8_der().expose(), written);
    // Every 32 bytes are a seed, zeros among them.
    let zeros = drawing(&[&"00".repeat(32)]).drawn(KeyKind::Ed25519);
    assert!(zeros.is_ok());
}

#[test]
fn a_key_drawn_signs_what_its_public_half_checks() {
    for (kind, drawn, algorithm) in [
        (
            KeyKind::Ec(Curve::P256),
            P256_KEY,
            Algorithm::EcdsaP256Sha256,
        ),
        (
            KeyKind::Ec(Curve::P384),
            P384_KEY,
            Algorithm::EcdsaP384Sha384,
        ),
        (KeyKind::Ed25519, SEED, Algorithm::Ed25519),
    ] {
        let crypto = drawing(&[drawn]);
        let key = crypto.drawn(kind).unwrap();
        assert!(signs(&crypto, &key, algorithm), "{kind}");
    }
}

#[test]
fn a_draw_that_is_no_scalar_is_drawn_again_and_one_draw_is_taken_at_a_time() {
    let zeros = "00".repeat(32);
    let ones = "ff".repeat(32);
    let expected = drawing(&[P256_KEY])
        .drawn(KeyKind::Ec(Curve::P256))
        .unwrap();
    let pkcs8 = |key: PrivateKey| key.pkcs8_der().expose().clone();
    for drawn in [
        vec![P256_ORDER, P256_KEY],
        vec![zeros.as_str(), P256_KEY],
        vec![P256_ORDER, ones.as_str(), zeros.as_str(), P256_KEY],
    ] {
        let mut more = drawn.clone();
        more.push("0102");
        let crypto = drawing(&more);
        let key = crypto.drawn(KeyKind::Ec(Curve::P256)).unwrap();
        assert_eq!(pkcs8(key), pkcs8(expected.clone()), "{drawn:?}");
        // The draws that made no scalar and the one that did, and no more.
        assert_eq!(left(&crypto), 2, "{drawn:?}");
    }
    // The order less one is the last scalar.
    let last = "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632550";
    assert!(drawing(&[last]).drawn(KeyKind::Ec(Curve::P256)).is_ok());
    let wide = drawing(&[P384_ORDER, P384_KEY]).drawn(KeyKind::Ec(Curve::P384));
    let alone = drawing(&[P384_KEY]).drawn(KeyKind::Ec(Curve::P384));
    assert_eq!(pkcs8(wide.unwrap()), pkcs8(alone.unwrap()));
}

#[test]
fn no_scalar_in_four_draws_is_no_key_and_a_fifth_is_not_drawn() {
    let ones = "ff".repeat(48);
    let zeros = "00".repeat(48);
    let crypto = drawing(&[P384_ORDER, &ones, &zeros, P384_ORDER, P384_KEY]);
    let refused = crypto.drawn(KeyKind::Ec(Curve::P384)).unwrap_err();
    assert_eq!(refused, DrawError::OutOfRange);
    assert_eq!(left(&crypto), 48);
    assert_eq!(refused.kind(), "out_of_range");
    assert_eq!(
        refused.to_string(),
        "no key was drawn: none of 4 draws was a scalar of the curve"
    );
    assert!(refused.source().is_none());
    let zeros = "00".repeat(32);
    let crypto = drawing(&[&zeros, &zeros, &zeros, &zeros, P256_KEY]);
    let refused = crypto.drawn(KeyKind::Ec(Curve::P256));
    assert_eq!(refused.unwrap_err(), DrawError::OutOfRange);
}

#[test]
fn a_source_that_runs_out_draws_no_key_and_says_why() {
    let short = &P256_KEY[..62];
    for (kind, drawn) in [
        (KeyKind::Ec(Curve::P256), vec![short]),
        (KeyKind::Ec(Curve::P384), vec![P256_KEY]),
        (KeyKind::Ec(Curve::P384), vec![P384_ORDER, &P384_KEY[..94]]),
        (KeyKind::Ed25519, vec![&SEED[..62]]),
    ] {
        let refused = drawing(&drawn).drawn(kind).unwrap_err();
        assert!(matches!(refused, DrawError::Random(_)), "{kind}");
        assert_eq!(refused.kind(), "unavailable");
        assert!(
            refused
                .to_string()
                .starts_with("no key was drawn: the host gave no random bytes"),
            "{refused}"
        );
        let source = refused.source().unwrap().to_string();
        assert!(
            source.starts_with("the host gave no random bytes"),
            "{source}"
        );
    }
}

#[test]
fn a_key_of_another_kind_is_not_drawn_and_nothing_is_drawn_for_it() {
    for kind in [
        KeyKind::Shared,
        KeyKind::Rsa,
        KeyKind::MlDsa44,
        KeyKind::MlDsa65,
        KeyKind::MlDsa87,
    ] {
        let crypto = RustCrypto::new(FakeRandom::of([7]));
        let refused = crypto.drawn(kind).unwrap_err();
        assert_eq!(refused, DrawError::Unsupported { kind });
        assert_eq!(refused.kind(), "unsupported");
        assert_eq!(refused.to_string(), format!("{kind} is not drawn here"));
        assert!(refused.source().is_none());
        assert_eq!(crypto.random().bytes(1).unwrap(), [7]);
    }
    let refused = DrawError::Unsupported { kind: KeyKind::Rsa };
    assert_eq!(refused.to_string(), "an RSA key is not drawn here");
}

#[cfg(feature = "rsa")]
mod rsa_drawn {
    use lunarlight_crypto::Material;

    use super::*;

    #[test]
    fn an_rsa_key_drawn_is_of_its_size_and_exponent_and_signs_what_its_half_checks() {
        let crypto = RustCrypto::new(FakeRandom::seeded(7));
        let key = crypto.drawn_rsa(2048).unwrap();
        assert_eq!((key.kind(), key.name()), (KeyKind::Rsa, None));
        let public = crypto.public_half(&key).unwrap();
        assert_eq!(public.bits(), 2048);
        let Material::Rsa { exponent, .. } = public.material() else {
            panic!("{public:?} is no RSA key");
        };
        assert_eq!(exponent, &RSA_DRAWN_EXPONENT.to_be_bytes()[1..]);
        assert!(public.takes());
        assert_eq!(key.carried(), Some(public));
        for algorithm in [Algorithm::RsaPkcs1Sha256, Algorithm::RsaPssSha512] {
            assert!(signs(&crypto, &key, algorithm), "{algorithm:?}");
        }
        // Its PKCS#8 is read back as the same key, from DER and from PEM.
        let again = PrivateKey::from_pkcs8(Secret::new(key.pkcs8_der().expose().clone()));
        assert_eq!(
            again.unwrap().pkcs8_der().expose(),
            key.pkcs8_der().expose()
        );
        let read = PrivateKey::from_pem(&Secret::new(key.to_pem().expose().clone()));
        assert_eq!(read.unwrap().pkcs8_der().expose(), key.pkcs8_der().expose());
    }

    #[test]
    fn the_same_bytes_draw_the_same_rsa_key_and_other_bytes_another() {
        let drawn = |seed| {
            let key = RustCrypto::new(FakeRandom::seeded(seed)).drawn_rsa(2048);
            key.unwrap().pkcs8_der().expose().clone()
        };
        assert_eq!(drawn(7), drawn(7));
        assert_ne!(drawn(7), drawn(8));
    }

    #[test]
    fn an_rsa_key_of_a_size_not_drawn_is_refused_before_anything_is_drawn() {
        for bits in [0, 1024, 2047, 2049, 2056, 6144, 8193, 16384] {
            let crypto = RustCrypto::new(FakeRandom::of([7]));
            let refused = crypto.drawn_rsa(bits).unwrap_err();
            assert_eq!(refused, DrawError::UnsupportedBits { bits });
            assert_eq!(refused.kind(), "unsupported_bits");
            assert_eq!(
                refused.to_string(),
                format!(
                    "an RSA key of {bits} bits is not drawn: one of 2048, 3072, 4096 or 8192 bits is"
                )
            );
            assert!(refused.source().is_none());
            assert_eq!(crypto.random().bytes(1).unwrap(), [7]);
        }
        assert_eq!(RSA_DRAWN_BITS, [2048, 3072, 4096, 8192]);
    }

    #[test]
    fn a_source_that_runs_out_draws_no_rsa_key_and_says_why() {
        // Each prime is searched for from one draw of its length, 128
        // bytes, so 200 bytes are the first prime and not the second.
        for left in [0, 1, 200] {
            let crypto = RustCrypto::new(FakeRandom::of(vec![0xa5; left]));
            let refused = crypto.drawn_rsa(2048).unwrap_err();
            assert!(matches!(refused, DrawError::Random(_)), "{refused:?}");
            assert_eq!(refused.kind(), "unavailable");
            let source = refused.source().unwrap().to_string();
            assert!(
                source.starts_with("the host gave no random bytes"),
                "{source}"
            );
        }
    }
}

#[test]
fn a_key_drawn_shows_its_kind_and_never_its_bytes() {
    let key = drawing(&[SEED]).drawn(KeyKind::Ed25519).unwrap();
    let shown = format!("{key:?} {key}");
    assert!(!shown.contains("157, 97"), "{shown}");
    assert!(shown.contains("Ed25519"), "{shown}");
}

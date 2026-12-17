use lunarlight_crypto::{Curve, KeyKind};
use lunarlight_rand::Undrawn;
use lunarlight_testkit::FakeRandom;

use super::*;

#[test]
fn a_scalar_is_not_zero_and_below_the_curve_s_order() {
    let mut below = ORDER;
    below[31] = 0x50;
    let mut one = [0; AGREEMENT_PRIVATE_LENGTH];
    one[31] = 1;
    for scalar in [one, below] {
        assert!(is_scalar(&scalar), "{scalar:02x?}");
    }
    for scalar in [
        [0; AGREEMENT_PRIVATE_LENGTH],
        ORDER,
        [0xff; AGREEMENT_PRIVATE_LENGTH],
    ] {
        assert!(!is_scalar(&scalar), "{scalar:02x?}");
    }
}

#[test]
fn a_scalar_is_drawn_again_where_it_is_none_four_times_at_most() {
    let past = [0xff; AGREEMENT_PRIVATE_LENGTH];
    let scalar = [7; AGREEMENT_PRIVATE_LENGTH];
    let drawn = |draws: &[[u8; AGREEMENT_PRIVATE_LENGTH]]| {
        drawn_scalar(&FakeRandom::of(draws.concat())).map(|bytes| *bytes)
    };
    assert_eq!(drawn(&[scalar]), Some(scalar));
    assert_eq!(drawn(&[past, ORDER, past, scalar]), Some(scalar));
    assert_eq!(drawn(&[past, past, past, past, scalar]), None);
    assert_eq!(drawn_scalar(&Undrawn).map(|bytes| *bytes), None);
}

#[test]
fn a_salt_is_the_bytes_drawn() {
    assert_eq!(
        drawn_salt(&FakeRandom::of([3; SALT_LENGTH])),
        Some([3; SALT_LENGTH])
    );
    assert_eq!(drawn_salt(&Undrawn), None);
}

#[test]
fn an_ed25519_signature_fits_at_its_length_with_a_point_and_scalar_taken() {
    // RFC 8032's first key, and a signature of a point that is not weak and
    // a scalar below the order.
    let key = PublicKey::ed25519(&[
        0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07,
        0x3a, 0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07,
        0x51, 0x1a,
    ])
    .unwrap();
    let point = key.material();
    let Material::Ed25519(point) = point else {
        panic!("an Ed25519 key");
    };
    let signature = [point.as_slice(), &[1; 32]].concat();
    assert!(fits(&key, &signature));
    assert!(!fits(&key, &signature[..63]));
    assert!(!fits(&key, &[signature.as_slice(), &[0]].concat()));
    assert!(!fits(&key, &signature[..31]));
    // A scalar at the order, and a signature's point of small order.
    assert!(!fits(&key, &[point.as_slice(), &[0xff; 32]].concat()));
    assert!(!fits(&key, &[[0; 32].as_slice(), &[1; 32]].concat()));
    let weak = PublicKey::ed25519(&[0; 32]).unwrap();
    assert!(!fits(&weak, &signature));
}

#[test]
fn an_ecdsa_or_rsa_signature_fits_at_the_length_of_its_key() {
    let ec = PublicKey::ec(Curve::P256, &p256_point()).unwrap();
    assert!(fits(&ec, &[1; 64]));
    assert!(!fits(&ec, &[1; 63]));
    assert!(!fits(&ec, &[1; 65]));
    let mut modulus = vec![0xff; 256];
    modulus[255] = 0xfd;
    let rsa = PublicKey::rsa(&modulus, &[1, 0, 1]).unwrap();
    assert!(fits(&rsa, &[1; 256]));
    assert!(!fits(&rsa, &[1; 255]));
    assert!(!fits(&rsa, &[1; 257]));
    let ml_dsa = PublicKey::ml_dsa(KeyKind::MlDsa44, &[0; 1312]).unwrap();
    assert!(!fits(&ml_dsa, &[1; 2420]));
}

/// P-256's generator, a point on the curve.
fn p256_point() -> Vec<u8> {
    let mut point = vec![0x04];
    point.extend_from_slice(&[
        0x6b, 0x17, 0xd1, 0xf2, 0xe1, 0x2c, 0x42, 0x47, 0xf8, 0xbc, 0xe6, 0xe5, 0x63, 0xa4, 0x40,
        0xf2, 0x77, 0x03, 0x7d, 0x81, 0x2d, 0xeb, 0x33, 0xa0, 0xf4, 0xa1, 0x39, 0x45, 0xd8, 0x98,
        0xc2, 0x96,
    ]);
    point.extend_from_slice(&[
        0x4f, 0xe3, 0x42, 0xe2, 0xfe, 0x1a, 0x7f, 0x9b, 0x8e, 0xe7, 0xeb, 0x4a, 0x7c, 0x0f, 0x9e,
        0x16, 0x2b, 0xce, 0x33, 0x57, 0x6b, 0x31, 0x5e, 0xce, 0xcb, 0xb6, 0x40, 0x68, 0x37, 0xbf,
        0x51, 0xf5,
    ]);
    point
}

#[test]
fn only_what_webcrypto_names_not_supported_is_unsupported() {
    assert!(unsupported(Some("NotSupportedError")));
    assert!(!unsupported(Some("DataError")));
    assert!(!unsupported(None));
}

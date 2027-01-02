use std::sync::Arc;

use lunarlight_crypto::PrivateKey;
use lunarlight_secret::Secret;

use super::*;
use crate::testing::{RFC7515_A2, example, pure};

#[test]
fn an_rsa_key_is_read_once_and_kept_by_its_bytes() {
    let pure = pure();
    let rsa = example(RFC7515_A2).key;
    let key = rsa.private().unwrap();
    let first = pure.rsa.read(key).unwrap();
    assert!(Arc::ptr_eq(&first, &pure.rsa.read(key).unwrap()));
    assert_eq!(pure.rsa.kept(), 1);
    assert!(!Arc::ptr_eq(
        &first,
        &crate::testing::pure().rsa.read(key).unwrap()
    ));
    assert_eq!(
        format!("{pure:?}"),
        "RustCrypto { rsa: Rsa { kept: 1, most: 16, fewest_bits: 2048, .. }, .. }"
    );
}

#[test]
fn clones_share_what_is_kept() {
    let first = RustCrypto::verifying();
    let second = first.clone();
    let rsa = example(RFC7515_A2).key;
    let key = rsa.private().unwrap();
    let read = first.rsa.read(key).unwrap();
    assert!(Arc::ptr_eq(&read, &second.rsa.read(key).unwrap()));
    assert_eq!(second.rsa.kept(), 1);
}

/// The same RSA key with an empty set of attributes after it: other bytes,
/// so it is kept apart.
fn rsa_der_with_attributes(key: &PrivateKey) -> Vec<u8> {
    let der = key.pkcs8_der().expose();
    let inner = &der[4..];
    let length = inner.len().saturating_add(2);
    let [high, low] = u16::try_from(length).unwrap().to_be_bytes();
    let mut out = vec![0x30, 0x82, high, low];
    out.extend_from_slice(inner);
    out.extend_from_slice(&[0xa0, 0x00]);
    out
}

#[test]
fn no_more_keys_are_kept_than_it_is_told() {
    let rsa = example(RFC7515_A2).key;
    let key = rsa.private().unwrap();
    let none = pure().keeping(0);
    assert!(!Arc::ptr_eq(
        &none.rsa.read(key).unwrap(),
        &none.rsa.read(key).unwrap()
    ));
    assert_eq!(none.rsa.kept(), 0);
    let other = PrivateKey::from_pkcs8(Secret::new(rsa_der_with_attributes(key))).unwrap();
    let one = pure().keeping(1);
    one.rsa.read(key).unwrap();
    assert_eq!(one.rsa.kept(), 1);
    one.rsa.read(&other).unwrap();
    assert_eq!(one.rsa.kept(), 1, "the first let go for the second");
    let two = pure().keeping(2);
    two.rsa.read(key).unwrap();
    two.rsa.read(&other).unwrap();
    assert_eq!(two.rsa.kept(), 2);
    assert_eq!(pure().rsa.most, KEPT);
    assert_eq!(KEPT, 16);
}

#[test]
fn a_key_that_is_not_one_is_not_kept() {
    let pure = pure();
    let toy = PrivateKey::from_pkcs1(&Secret::new(vec![
        0x30, 0x1c, 0x02, 0x01, 0x00, 0x02, 0x02, 0x00, 0xc5, 0x02, 0x01, 0x03, 0x02, 0x01, 0x05,
        0x02, 0x01, 0x07, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x0d, 0x02, 0x01, 0x11, 0x02, 0x01, 0x13,
    ]))
    .unwrap();
    assert!(pure.rsa.read(&toy).is_none());
    assert_eq!(pure.rsa.kept(), 0);
}

#[test]
fn rsa_keys_are_taken_from_the_floor_it_is_told_and_never_below_the_library_s() {
    assert_eq!(FEWEST_RSA_BITS, 2048);
    assert_eq!(MOST_RSA_BITS, 8192);
    assert_eq!(MOST_RSA_BITS, rsa::PublicKey::MAX_SIZE);
    assert_eq!(pure().rsa.bits(), 2048..=8192);
    assert_eq!(pure().taking_rsa_from(3072).rsa.bits(), 3072..=8192);
    assert_eq!(pure().taking_rsa_from(1024).rsa.bits(), 1024..=8192);
    assert_eq!(pure().taking_rsa_from(1023).rsa.bits(), 1024..=8192);
    assert_eq!(pure().taking_rsa_from(0).rsa.bits(), 1024..=8192);
    assert_eq!(pure().taking_rsa_from(1025).rsa.bits(), 1025..=8192);
}

#[test]
fn a_key_is_taken_exactly_where_a_signature_is_checked_with_it() {
    use lunarlight_crypto::{Algorithm, CryptoError, PublicKey};

    let pure = RustCrypto::verifying();
    let rsa = |modulus: &[u8], exponent: &[u8]| PublicKey::rsa(modulus, exponent).unwrap();
    let odd = [0xff; 256];
    let mut even = odd;
    even[255] = 0xfe;
    for (key, taken) in [
        (rsa(&odd, &[1, 0, 1]), true),
        (rsa(&odd[1..], &[1, 0, 1]), false),
        (rsa(&even, &[1, 0, 1]), false),
        (rsa(&odd, &[2]), false),
        (PublicKey::ed25519(&[0; 32]).unwrap(), true),
    ] {
        assert_eq!(pure.takes(&key), taken, "{key:?}");
        if let Some(algorithm) = [Algorithm::RsaPkcs1Sha256, Algorithm::Ed25519]
            .into_iter()
            .find(|algorithm| algorithm.fits(key.kind()))
        {
            let refused = pure.verified(algorithm, (&key).into(), b"m", &[0; 256])
                == Err(CryptoError::Refused { name: None });
            assert_eq!(refused, !taken, "{key:?}");
        }
    }
    assert!(
        RustCrypto::verifying()
            .taking_rsa_from(2040)
            .takes(&rsa(&odd[1..], &[1, 0, 1]))
    );
}

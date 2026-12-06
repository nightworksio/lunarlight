use std::sync::Arc;

use lunarlight_secret::Secret;

use super::*;
use crate::testing::{RFC7515_A2, example, pure};

#[test]
fn an_rsa_key_is_read_once_and_kept_by_its_bytes() {
    let pure = pure();
    let rsa = example(RFC7515_A2).key;
    let key = rsa.private().unwrap();
    let first = pure.rsa_key(key).unwrap();
    assert!(Arc::ptr_eq(&first, &pure.rsa_key(key).unwrap()));
    assert_eq!(pure.kept(), 1);
    assert!(!Arc::ptr_eq(&first, &testing::pure().rsa_key(key).unwrap()));
    assert_eq!(
        format!("{pure:?}"),
        "RustCrypto { kept: 1, most: 16, fewest_rsa_bits: 2048, .. }"
    );
}

#[test]
fn clones_share_what_is_kept() {
    let first = RustCrypto::verifying();
    let second = first.clone();
    let rsa = example(RFC7515_A2).key;
    let key = rsa.private().unwrap();
    let read = first.rsa_key(key).unwrap();
    assert!(Arc::ptr_eq(&read, &second.rsa_key(key).unwrap()));
    assert_eq!(second.kept(), 1);
}

/// The same RSA key with an empty set of attributes after it: other bytes,
/// so it is kept apart.
fn rsa_der_with_attributes(key: &PrivateKey) -> Vec<u8> {
    let der = key.pkcs8_der().expose();
    let inner = &der[4..];
    let length = inner.len() + 2;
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
        &none.rsa_key(key).unwrap(),
        &none.rsa_key(key).unwrap()
    ));
    assert_eq!(none.kept(), 0);
    let other = PrivateKey::from_pkcs8(Secret::new(rsa_der_with_attributes(key))).unwrap();
    let one = pure().keeping(1);
    one.rsa_key(key).unwrap();
    assert_eq!(one.kept(), 1);
    one.rsa_key(&other).unwrap();
    assert_eq!(one.kept(), 1, "the first let go for the second");
    let two = pure().keeping(2);
    two.rsa_key(key).unwrap();
    two.rsa_key(&other).unwrap();
    assert_eq!(two.kept(), 2);
    assert_eq!(pure().most, KEPT);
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
    assert!(pure.rsa_key(&toy).is_none());
    assert_eq!(pure.kept(), 0);
}

#[test]
fn rsa_keys_are_taken_from_the_floor_it_is_told_and_never_below_the_library_s() {
    assert_eq!(FEWEST_RSA_BITS, 2048);
    assert_eq!(MOST_RSA_BITS, 8192);
    assert_eq!(pure().rsa_bits(), 2048..=8192);
    assert_eq!(pure().taking_rsa_from(3072).rsa_bits(), 3072..=8192);
    assert_eq!(pure().taking_rsa_from(1024).rsa_bits(), 1024..=8192);
    assert_eq!(pure().taking_rsa_from(1023).rsa_bits(), 1024..=8192);
    assert_eq!(pure().taking_rsa_from(0).rsa_bits(), 1024..=8192);
    assert_eq!(pure().taking_rsa_from(1025).rsa_bits(), 1025..=8192);
}

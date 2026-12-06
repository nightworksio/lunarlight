use std::sync::Arc;

use super::*;
use crate::testing::{RFC7515_A2, example};

#[test]
fn an_rsa_key_is_read_once_and_kept_by_its_bytes() {
    let ring = Ring::new();
    let rsa = example(RFC7515_A2).key;
    let key = rsa.private().unwrap();
    let first = ring.rsa_pair(key).unwrap();
    assert!(Arc::ptr_eq(&first, &ring.rsa_pair(key).unwrap()));
    assert!(
        Arc::ptr_eq(&first, &ring.clone().rsa_pair(key).unwrap()),
        "clones share"
    );
    assert_eq!(ring.kept(), 1);
    assert!(!Arc::ptr_eq(&first, &Ring::new().rsa_pair(key).unwrap()));
    assert_eq!(format!("{ring:?}"), "Ring { kept: 1, most: 16, .. }");
}

#[test]
fn no_more_keys_are_kept_than_it_is_told() {
    let rsa = example(RFC7515_A2).key;
    let key = rsa.private().unwrap();
    let none = Ring::keeping(0);
    assert!(!Arc::ptr_eq(
        &none.rsa_pair(key).unwrap(),
        &none.rsa_pair(key).unwrap()
    ));
    assert_eq!(none.kept(), 0);
    let one = Ring::keeping(1);
    one.rsa_pair(key).unwrap();
    assert_eq!(one.kept(), 1);
    let other =
        PrivateKey::from_pkcs8(lunarlight_secret::Secret::new(rsa_der_with_attributes(key)))
            .unwrap();
    one.rsa_pair(&other).unwrap();
    assert_eq!(one.kept(), 1, "the first let go for the second");
    assert_eq!(Ring::default().most, KEPT);
    assert_eq!(KEPT, 16);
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
fn a_key_that_is_not_one_is_not_kept() {
    let ring = Ring::new();
    let toy = lunarlight_crypto::PrivateKey::from_pkcs1(&lunarlight_secret::Secret::new(vec![
        0x30, 0x1c, 0x02, 0x01, 0x00, 0x02, 0x02, 0x00, 0xc5, 0x02, 0x01, 0x03, 0x02, 0x01, 0x05,
        0x02, 0x01, 0x07, 0x02, 0x01, 0x0b, 0x02, 0x01, 0x0d, 0x02, 0x01, 0x11, 0x02, 0x01, 0x13,
    ]))
    .unwrap();
    assert!(ring.rsa_pair(&toy).is_none());
    assert_eq!(ring.kept(), 0);
}

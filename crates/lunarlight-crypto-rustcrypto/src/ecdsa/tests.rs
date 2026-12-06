use super::*;
use crate::testing::{rfc6979, unhex};

/// What RFC 6979 signs `sample` as on P-256 over SHA-256 (appendix A.2.5).
const P256_SAMPLE: &str = "efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716\
                           f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8";

/// What RFC 6979 signs `sample` as on P-384 over SHA-384 (appendix A.2.6).
const P384_SAMPLE: &str = "94edbb92a5ecb8aad4736e56c691916b3f88140666ce9fa73d64c4ea95ad133c\
                           81a648152e44acf96e36dd1e80fabe46\
                           99ef4aeb15f178cea1fe40db2603138f130e740a19624526203b6351d0a3a94f\
                           a329c145786e679e7b82c71a38628ac8";

/// The functions of one curve, so both are held to the same.
type Functions = (
    fn(&[u8], &[u8]) -> Option<Vec<u8>>,
    fn(&[u8]) -> Option<Vec<u8>>,
    fn(&[u8], &[u8], &[u8]) -> bool,
);

const CURVES: [(bool, Functions, &str); 2] = [
    (false, (p256::signed, p256::half, p256::holds), P256_SAMPLE),
    (true, (p384::signed, p384::half, p384::holds), P384_SAMPLE),
];

#[test]
fn a_signature_is_the_one_rfc_6979_prints_and_holds_under_the_key_s_public_half() {
    for (wide, (signed, half, holds), sample) in CURVES {
        let key = rfc6979(wide);
        let der = key.private().unwrap().pkcs8_der().expose();
        let signature = signed(der, b"sample").unwrap();
        assert_eq!(signature, unhex(sample), "{wide}");
        let point = half(der).unwrap();
        let lunarlight_crypto::Material::Ec {
            point: published, ..
        } = key.public().unwrap().material()
        else {
            panic!("not an elliptic curve key");
        };
        assert_eq!(point, published);
        assert!(holds(&point, b"sample", &signature));
        assert!(!holds(&point, b"simple", &signature));
        let mut changed = signature.clone();
        changed[3] ^= 1;
        assert!(!holds(&point, b"sample", &changed));
        assert!(!holds(&point, b"sample", &signature[1..]));
        assert!(!holds(&point, b"sample", &[]));
        assert!(!holds(&point, b"sample", &vec![0; signature.len()]));
    }
}

#[test]
fn a_point_that_is_not_on_the_curve_signed_nothing() {
    for (wide, (signed, half, holds), _) in CURVES {
        let key = rfc6979(wide);
        let der = key.private().unwrap().pkcs8_der().expose();
        let signature = signed(der, b"sample").unwrap();
        let mut point = half(der).unwrap();
        *point.last_mut().unwrap() ^= 1;
        assert!(!holds(&point, b"sample", &signature));
        assert!(!holds(&[], b"sample", &signature));
    }
}

#[test]
fn a_key_of_the_other_curve_and_bytes_that_are_no_key_are_refused() {
    let narrow = rfc6979(false);
    let wide = rfc6979(true);
    let narrow = narrow.private().unwrap().pkcs8_der().expose();
    let wide = wide.private().unwrap().pkcs8_der().expose();
    assert_eq!(p256::signed(wide, b"m"), None);
    assert_eq!(p256::half(wide), None);
    assert_eq!(p384::signed(narrow, b"m"), None);
    assert_eq!(p384::half(narrow), None);
    assert_eq!(p256::signed(&[0x30, 0], b"m"), None);
    assert_eq!(p384::half(&[]), None);
}

use lunarlight_testkit::vectors::unhex;

use super::*;
use crate::scheme::Hash;
use crate::testing::rfc6979;

/// What RFC 6979 signs `sample` as on P-256 over SHA-256 (appendix A.2.5).
const P256_SAMPLE: &str = "efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716\
                           f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8";

/// What RFC 6979 signs `sample` as on P-384 over SHA-384 (appendix A.2.6).
const P384_SAMPLE: &str = "94edbb92a5ecb8aad4736e56c691916b3f88140666ce9fa73d64c4ea95ad133c\
                           81a648152e44acf96e36dd1e80fabe46\
                           99ef4aeb15f178cea1fe40db2603138f130e740a19624526203b6351d0a3a94f\
                           a329c145786e679e7b82c71a38628ac8";

/// What RFC 6979 signs `sample` as on P-256 over SHA-384 (appendix A.2.5).
const P256_SHA384_SAMPLE: &str = "0eafea039b20e9b42309fb1d89e213057cbf973dc0cfc8f129edddc800ef7719\
     4861f0491e6998b9455193e34e7b0d284ddd7149a74b95b9261f13abde940954";

/// What RFC 6979 signs `sample` as on P-384 over SHA-256 (appendix A.2.6).
const P384_SHA256_SAMPLE: &str = "21b13d1e013c7fa1392d03c5f99af8b30c570c6f98d4ea8e354b63a21d3daa33\
     bde1e888e63355d92fa2b3c36d8fb2cd\
     f3aa443fb107745bf4bd77cb3891674632068a10ca67e3d45db2266fa7d1feeb\
     efdc63eccd1ac42ec0cb8668a4fa0ab0";

/// The functions of one curve, so both are held to the same.
type Functions = (
    fn(&[u8], Hash, &[u8]) -> Option<Vec<u8>>,
    fn(&[u8]) -> Option<Vec<u8>>,
    fn(&[u8], Hash, &[u8], &[u8]) -> bool,
);

const CURVES: [(bool, Functions, Hash, &str); 4] = [
    (
        false,
        (p256::signed, p256::half, p256::holds),
        Hash::Sha256,
        P256_SAMPLE,
    ),
    (
        false,
        (p256::signed, p256::half, p256::holds),
        Hash::Sha384,
        P256_SHA384_SAMPLE,
    ),
    (
        true,
        (p384::signed, p384::half, p384::holds),
        Hash::Sha256,
        P384_SHA256_SAMPLE,
    ),
    (
        true,
        (p384::signed, p384::half, p384::holds),
        Hash::Sha384,
        P384_SAMPLE,
    ),
];

#[test]
fn a_signature_is_the_one_rfc_6979_prints_and_holds_under_the_key_s_public_half() {
    for (wide, (signed, half, holds), hash, sample) in CURVES {
        let key = rfc6979(wide);
        let der = key.private().unwrap().pkcs8_der().expose();
        let signature = signed(der, hash, b"sample").unwrap();
        assert_eq!(signature, unhex(sample).unwrap(), "{wide} {hash:?}");
        let point = half(der).unwrap();
        let lunarlight_crypto::Material::Ec {
            point: published, ..
        } = key.public().unwrap().material()
        else {
            panic!("not an elliptic curve key");
        };
        assert_eq!(point, published);
        let other = if hash == Hash::Sha256 {
            Hash::Sha384
        } else {
            Hash::Sha256
        };
        assert!(holds(&point, hash, b"sample", &signature));
        assert!(!holds(&point, other, b"sample", &signature));
        assert!(!holds(&point, hash, b"simple", &signature));
        let mut changed = signature.clone();
        changed[3] ^= 1;
        assert!(!holds(&point, hash, b"sample", &changed));
        assert!(!holds(&point, hash, b"sample", &signature[1..]));
        assert!(!holds(&point, hash, b"sample", &[]));
        assert!(!holds(&point, hash, b"sample", &vec![0; signature.len()]));
    }
}

#[test]
fn a_point_that_is_not_on_the_curve_signed_nothing() {
    for (wide, (signed, half, holds), hash, _) in CURVES {
        let key = rfc6979(wide);
        let der = key.private().unwrap().pkcs8_der().expose();
        let signature = signed(der, hash, b"sample").unwrap();
        let mut point = half(der).unwrap();
        *point.last_mut().unwrap() ^= 1;
        assert!(!holds(&point, hash, b"sample", &signature));
        assert!(!holds(&[], hash, b"sample", &signature));
    }
}

#[test]
fn a_key_of_the_other_curve_and_bytes_that_are_no_key_are_refused() {
    let narrow = rfc6979(false);
    let wide = rfc6979(true);
    let narrow = narrow.private().unwrap().pkcs8_der().expose();
    let wide = wide.private().unwrap().pkcs8_der().expose();
    assert_eq!(p256::signed(wide, Hash::Sha256, b"m"), None);
    assert_eq!(p256::half(wide), None);
    assert_eq!(p384::signed(narrow, Hash::Sha384, b"m"), None);
    assert_eq!(p384::half(narrow), None);
    assert_eq!(p256::signed(&[0x30, 0], Hash::Sha256, b"m"), None);
    assert_eq!(p384::half(&[]), None);
}

// SHA-512 is a hash of the schemes where RSA, which signs over it, is built.
#[cfg(feature = "rsa")]
#[test]
fn a_hash_longer_than_the_curve_is_cut_to_its_bits() {
    for (wide, (signed, half, holds), _, _) in CURVES {
        let key = rfc6979(wide);
        let der = key.private().unwrap().pkcs8_der().expose();
        let signature = signed(der, Hash::Sha512, b"sample").unwrap();
        assert_eq!(
            signed(der, Hash::Sha512, b"sample"),
            Some(signature.clone())
        );
        let point = half(der).unwrap();
        assert!(holds(&point, Hash::Sha512, b"sample", &signature));
        assert!(!holds(&point, Hash::Sha384, b"sample", &signature));
    }
}

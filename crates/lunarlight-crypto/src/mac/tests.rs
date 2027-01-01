use lunarlight_secret::Secret;
use lunarlight_testkit::vectors::{hex, unhex};

use super::*;

/// The key whose bytes are `bytes`.
fn key(bytes: &[u8]) -> SharedKey {
    SharedKey::new(Secret::new(bytes.to_vec())).unwrap()
}

#[test]
fn each_hash_gives_rfc_4231_s_first_case() {
    // RFC 4231, section 4.2, and RFC 2202's first case for SHA-1.
    let under = key(&[0x0b; 20]);
    for (hash, tag) in [
        (Hash::Sha1, "b617318655057264e28bc0b6fb378c8ef146be00"),
        (
            Hash::Sha256,
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
        ),
        (
            Hash::Sha384,
            "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59c\
             faea9ea9076ede7f4af152e8b2fa9cb6",
        ),
        (
            Hash::Sha512,
            "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cde\
             daa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854",
        ),
    ] {
        let made = hmac(&under, hash, b"Hi There");
        assert_eq!(hex(&made), tag, "{}", hash.name());
        assert_eq!(made.len(), hash.length());
        assert!(hmac_holds(&under, hash, b"Hi There", &made));
        assert_eq!(hmac_under(&[0x0b; 20], hash, b"Hi There"), made);
    }
}

#[test]
fn a_key_longer_than_the_block_is_hashed_first() {
    // RFC 4231, section 4.7: a key of 131 bytes.
    let tag = hmac(
        &key(&[0xaa; 131]),
        Hash::Sha256,
        b"Test Using Larger Than Block-Size Key - Hash Key First",
    );
    assert_eq!(
        hex(&tag),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
}

#[test]
fn a_tag_holds_for_its_key_its_hash_and_its_message_alone() {
    let under = key(b"Jefe");
    let message = b"what do ya want for nothing?";
    let tag = hmac(&under, Hash::Sha256, message);
    assert_eq!(
        tag,
        unhex("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843").unwrap()
    );
    assert!(hmac_holds(&under, Hash::Sha256, message, &tag));
    assert!(!hmac_holds(&under, Hash::Sha256, b"what do ya want", &tag));
    assert!(!hmac_holds(&key(b"Jeff"), Hash::Sha256, message, &tag));
    assert!(!hmac_holds(&under, Hash::Sha512, message, &tag));
    let mut changed = tag.clone();
    changed[31] ^= 1;
    assert!(!hmac_holds(&under, Hash::Sha256, message, &changed));
    // A tag cut short, or one with a byte more, is not the HMAC.
    assert!(!hmac_holds(&under, Hash::Sha256, message, &tag[..16]));
    assert!(!hmac_holds(
        &under,
        Hash::Sha256,
        message,
        &[tag.as_slice(), &[0]].concat()
    ));
    assert!(!hmac_holds(&under, Hash::Sha256, message, &[]));
}

#[test]
fn each_hash_is_keyed_and_differs_from_the_others() {
    let under = key(b"key");
    let tags: Vec<Vec<u8>> = Hash::ALL
        .into_iter()
        .map(|hash| hmac(&under, hash, b"message"))
        .collect();
    for (hash, tag) in Hash::ALL.into_iter().zip(&tags) {
        assert_eq!(tag.len(), hash.length());
        assert_ne!(*tag, hash.digest(b"message"), "{}", hash.name());
        assert!(hmac_holds(&under, hash, b"message", tag));
        assert!(!hmac_holds(&key(b"other"), hash, b"message", tag));
    }
}

#[test]
fn a_key_of_the_block_s_length_is_padded_and_one_longer_is_hashed() {
    // Worked out by Python's `hmac`, from keys of the byte 0x2a.
    for (hash, length, tag) in [
        (Hash::Sha1, 63, "9b90286b718b7810884e82f37896569c6059ee1b"),
        (Hash::Sha1, 64, "5c9b2184ea1e4e17959dbc5daeadfe661af36c99"),
        (Hash::Sha1, 65, "7a235003a5cd2505359b149b78e7779aed33639c"),
        (
            Hash::Sha256,
            63,
            "3bd3f6598fce9350bd7fd6cdb2f8b547c92e011fe50f803d747947db344adc94",
        ),
        (
            Hash::Sha256,
            64,
            "ebf4728ebe65a16a8ac4913e14d3af328019bde3bbd039673925ef397669c4cc",
        ),
        (
            Hash::Sha256,
            65,
            "df73349725aa7de8102ba8710fb48ad3fb3f60ecb05b1545dcfc3d8d00c95195",
        ),
        (
            Hash::Sha384,
            127,
            "b195cd509ed9ee0249eb5dc062da99808af6426065c6872485e217645ed1c68138305ad488ab0e9296a4ebd5016ba8c5",
        ),
        (
            Hash::Sha384,
            128,
            "9bd3bb1ce74413043428c9afd8fa3855f281a38b64705fdce2d02436d305a218f643659e3518f75f701f41b30e9f260a",
        ),
        (
            Hash::Sha384,
            129,
            "987d55467234e91839cc6aaa4f14bab96c4b0d068d792de8088586f89ef473d9505503fc689ca7c3c02a5ddfbb2fe294",
        ),
        (
            Hash::Sha512,
            127,
            "4921ca6e622853975527257d1d1782b6732e10fcb609b72a3c3c5019c7a9b137776519aaeafab317dbb8af999e25ff65f4a2a08220bc5b9c999e700f87e25607",
        ),
        (
            Hash::Sha512,
            128,
            "1aa9d017a2333224ea0ada77f3574c8d8f5497567f58aa63581dd9d999ac96edfe91da67e794b0315d9924d2f28f5aa7cb1788f166c92299172515bc21fd8535",
        ),
        (
            Hash::Sha512,
            129,
            "4976e7f7daa30061c0ab717d99aeae79d99d7e17ed53766409f4f12f69e7e39c0ca884020d205a45334eceb0b220e7ff86dac35055a3b08122c07ab5fe4f5517",
        ),
    ] {
        let made = hmac(&key(&vec![0x2a; length]), hash, b"at the edge of the block");
        assert_eq!(hex(&made), tag, "{} {length}", hash.name());
    }
}

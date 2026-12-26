use super::*;

/// The bytes `text` writes in hex.
fn hex(text: &str) -> Vec<u8> {
    lunarlight_testkit::vectors::unhex(text).unwrap()
}

#[test]
fn every_hash_derives_for_every_use_as_openssl_does() {
    // What `openssl kdf -keylen <length> -kdfopt digest:<hash> -kdfopt
    // hexpass:<password> -kdfopt hexsalt:<00 to 08> -kdfopt iter:3 -kdfopt
    // id:<use> PKCS12KDF` answers, the password as a `BMPString` ending in
    // two zero bytes. The longest take more hashes than one.
    let salt: Vec<u8> = (0..9).collect();
    for (hash, purpose, expected) in [
        (
            Hash::Sha1,
            Use::Key,
            "9223aafcb4e2835c3cea1128cdd99fc428c1861e0a258fa9",
        ),
        (Hash::Sha1, Use::Iv, "3a7c749c0e496ddf"),
        (
            Hash::Sha1,
            Use::Key,
            "9223aafcb4e2835c3cea1128cdd99fc428c1861e0a258fa989df1978cb138c4ee966ee94\
             15e571a2d161f14638a6199bc902b2e06b8f06ca49e00d503f4406f7ddbfece63a1e40d3\
             ba5a1989892a3dc95459940f289262da509ef218e5cc6db0c76b1e9c",
        ),
        (
            Hash::Sha256,
            Use::Mac,
            "1a0b61cf3e1cda1ca8693f43b0e6aaca778e886c7a91b14a403fe15cb5b8e519",
        ),
        (
            Hash::Sha384,
            Use::Mac,
            "63fad1ff4fcc3315a4952db38b6385eeda7e14747fe2cd619c3408e792cd6eb8005c7c08\
             a4da7f3f2257fcc2911bc44d",
        ),
        (
            Hash::Sha512,
            Use::Mac,
            "e4d424d278eb4ec9688dac0f2499138c372bf0b80dba94895301ce68730349694db35329\
             873d773ff1063fbc2c3889403f861797b81b1a0377b8f4aacbc3821f",
        ),
        (
            Hash::Sha512,
            Use::Key,
            "12e9d73f86b71f25fb64e221868b82326ad5fda11ba5b9fdd399b7f9f3aec7dd7b48beb2\
             7b4ad2a464839c20478c06344c84a3e9dcb66940278a267c0331087a8ee53fb3febb9fba\
             38cb215cc4a3376d7e3e0a792d76ff76af1e679e75d6b95b916e62322b36829b646a677f\
             4c301ab4835258625502fc4a0332fca7e61f4adc5730041659e01c0ad8902ac574235cf6\
             b07214f38547e8b2800759b1dd49fe3fa1c5aa994853823640057d968ea0ff47cdba692d\
             4cbcee253bc55dd5f007fd401c803a78b2972ff7",
        ),
    ] {
        let expected = hex(expected);
        let length = expected.len();
        let taken = derived(hash, purpose, "Caf\u{e9} \u{1f600}", &salt, 3, length);
        assert_eq!(*taken, expected, "{hash:?} {purpose:?} {length}");
    }
}

#[test]
fn a_block_is_raised_by_the_hash_and_one_with_its_carry() {
    let mut block = vec![0x00, 0x00, 0xff, 0xfe];
    raise(&mut block, &[0x00, 0x01]);
    // 0000fffe + 00010001 + 1 = 00020000.
    assert_eq!(block, [0x00, 0x02, 0x00, 0x00]);
    // The carry past the first byte is let go.
    let mut block = vec![0xff; 4];
    raise(&mut block, &[0x00]);
    assert_eq!(block, [0; 4]);
}

#[test]
fn pbkdf2_derives_over_every_hash() {
    // RFC 6070's second case, and Python's `hashlib.pbkdf2_hmac` for the
    // same password, salt and count over the others.
    for (hash, expected) in [
        (Hash::Sha1, "ea6c014dc72d6f8ccd1ed92ace1d41f0d8de8957"),
        (Hash::Sha256, "ae4d0c95af6b46d32d0adff928f06dd02a303f8e"),
        (Hash::Sha384, "54f775c6d790f21930459162fc535dbf04a93918"),
        (Hash::Sha512, "e1d9c16aa681708a45f5c7c4e215ceb66e011a2e"),
    ] {
        let taken = pbkdf2(hash, "password", b"salt", 2, 20);
        assert_eq!(*taken, hex(expected), "{hash:?}");
    }
}

use super::*;

/// The SHA-256 of `store-reader`, worked out by Python's `hashlib`.
const STORE_READER: &str = "50a3e36fe5e5cf4df1ef25c848017249883e6b9830a2a31bfdbace74fce2f4df";

#[test]
fn a_hash_is_sha256_and_64_lowercase_hex_digits_and_holds_its_token_alone() {
    let hash = Hash::of("store-reader");
    let written = hash.to_string();
    assert!(written.starts_with("sha256:"));
    assert_eq!(written.len(), 71);
    assert_eq!(Hash::read(&written), Ok(hash));
    assert_eq!(hash.hex(), written["sha256:".len()..]);
    assert!(hash.holds("store-reader"));
    assert!(!hash.holds("status-reader"));
    assert_eq!(format!("{hash:?}"), format!("Hash({written})"));
    for unwritten in [
        hash.hex(),
        format!("sha256:{}", hash.hex().to_uppercase()),
        format!("sha256:{}", &hash.hex()[1..]),
        format!("sha256:{}0", hash.hex()),
        format!("md5:{}", hash.hex()),
        format!("sha256:{}g", &hash.hex()[1..]),
    ] {
        assert_eq!(
            Hash::read(&unwritten).map_err(|error| error.kind()),
            Err("bad_hash"),
            "{unwritten}"
        );
    }
}

#[test]
fn a_hash_kept_as_its_digits_alone_is_read_by_a_reader_of_its_own() {
    let hash = Hash::of("store-reader");
    assert_eq!(Hash::read_hex(STORE_READER), Ok(hash));
    assert_eq!(Hash::read_hex(&hash.hex()), Ok(hash));
    for unwritten in [
        hash.to_string(),
        STORE_READER.to_uppercase(),
        STORE_READER[1..].to_owned(),
        format!("{STORE_READER}0"),
        format!("{}g", &STORE_READER[1..]),
        String::new(),
    ] {
        let refused = Hash::read_hex(&unwritten).map_err(|error| error.kind());
        assert_eq!(refused, Err("bad_hash"), "{unwritten}");
    }
}

#[test]
fn a_hash_is_the_sha256_of_the_token_s_utf8() {
    // `printf 'abc' | sha256sum`, FIPS 180-2's first example.
    assert_eq!(
        Hash::of("abc").to_string(),
        "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(Hash::of("store-reader").hex(), STORE_READER);
    assert_eq!(Hash::of("abc").digest(), &Digest::of(b"abc"));
}

#[test]
fn a_token_is_found_among_the_hashes_a_list_keeps() {
    let old = Hash::of("old");
    let new = Hash::of("new");
    let kept = [old, new];
    assert_eq!(Hash::among(&kept, "new"), Some(&new));
    assert_eq!(Hash::among(&kept, "old"), Some(&old));
    assert_eq!(Hash::among(&kept, "other"), None);
    assert_eq!(Hash::among(&[], "new"), None);
}

#[test]
fn two_hashes_are_equal_where_their_digests_are() {
    assert_eq!(Hash::of("a"), Hash::of("a"));
    assert_ne!(Hash::of("a"), Hash::of("b"));
}

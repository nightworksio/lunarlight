use super::*;

fn hex(hash: Hash, bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&hash.digest(bytes))
}

#[test]
fn each_hash_digests_abc_as_fips_180_gives_it() {
    for (hash, digest) in [
        (Hash::Sha1, "a9993e364706816aba3e25717850c26c9cd0d89d"),
        (
            Hash::Sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            Hash::Sha384,
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed\
             8086072ba1e7cc2358baeca134c825a7",
        ),
        (
            Hash::Sha512,
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
        ),
    ] {
        assert_eq!(hex(hash, b"abc"), digest, "{}", hash.name());
        assert_eq!(hash.digest(b"").len(), hash.length());
    }
}

#[test]
fn a_hash_is_found_again_by_its_name_in_its_case_alone() {
    for hash in Hash::ALL {
        assert_eq!(Hash::from_name(hash.name()), Some(hash));
        assert_eq!(Hash::from_name(&hash.name().to_lowercase()), None);
    }
    assert_eq!(Hash::Sha1.name(), "SHA-1");
    assert_eq!(Hash::Sha512.name(), "SHA-512");
    for name in ["", "SHA256", "sha-256", "SHA-224", "MD5", "SHAKE256"] {
        assert_eq!(Hash::from_name(name), None, "{name}");
    }
}

#[test]
fn every_hash_is_listed_shortest_first() {
    assert_eq!(Hash::ALL.map(Hash::length), [20, 32, 48, 64]);
}

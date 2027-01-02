use super::*;

/// The body of RFC 9530's examples, and of RFC 9421's.
const BODY: &[u8] = br#"{"hello": "world"}"#;
/// RFC 9530, section 2, and RFC 9421, appendix B.2.
const SHA_256: &str = "sha-256=:X48E9qOokqqrvdts8nOJRJN3OWDUoyWxBf7kbu9DBPE=:";
const SHA_512: &str = "sha-512=:WZDPaVn/7XgHaAy8pmojAkGWoRx2UFChF41A2svX+TaPm+AbwAgBWnrIiYllu7BNNyealdVLvRwEmTHWXvJwew==:";

#[test]
fn a_body_s_digest_is_written_as_the_rfcs_write_it() {
    assert_eq!(Hash::Sha256.field(BODY), SHA_256);
    assert_eq!(Hash::Sha512.field(BODY), SHA_512);
    assert_eq!(
        Hash::Sha256.field(b""),
        "sha-256=:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=:"
    );
    assert_eq!(Hash::Sha256.digest(BODY).len(), 32);
    assert_eq!(Hash::Sha512.digest(BODY).len(), 64);
}

#[test]
fn an_algorithm_is_named_by_its_lower_case_key() {
    assert_eq!(Hash::from_key("sha-256"), Some(Hash::Sha256));
    assert_eq!(Hash::from_key("sha-512"), Some(Hash::Sha512));
    for key in ["SHA-256", "sha", "md5", "unixsum", ""] {
        assert_eq!(Hash::from_key(key), None, "{key}");
    }
}

#[test]
fn a_digest_names_the_body_it_was_made_of() {
    for (field, hash) in [
        (SHA_256.to_owned(), Hash::Sha256),
        (SHA_512.to_owned(), Hash::Sha512),
        (format!("{SHA_512}, {SHA_256}"), Hash::Sha512),
        (format!("unixsum=:AAAA:, md5=1, {SHA_256}"), Hash::Sha256),
        (format!("{SHA_256};p=1"), Hash::Sha256),
    ] {
        assert_eq!(check(&field, BODY, 1024), Ok(hash), "{field}");
    }
}

#[test]
fn a_digest_of_another_body_or_of_no_algorithm_checked_names_nothing() {
    for (field, refused) in [
        (
            Hash::Sha256.field(b"other"),
            DigestError::Mismatch { hash: Hash::Sha256 },
        ),
        (
            format!("{SHA_256}, sha-512=:AAAA:"),
            DigestError::Mismatch { hash: Hash::Sha512 },
        ),
        (
            "unixsum=:AAAA:, sha=:AAAA:".to_owned(),
            DigestError::Unknown,
        ),
        (String::new(), DigestError::Unknown),
        ("sha-256=(:AAAA:)".to_owned(), DigestError::Malformed),
        ("sha-256=\"text\"".to_owned(), DigestError::Malformed),
        ("sha-256".to_owned(), DigestError::Malformed),
        ("not a dictionary".to_owned(), DigestError::Malformed),
    ] {
        assert_eq!(check(&field, BODY, 1024), Err(refused), "{field}");
    }
}

#[test]
fn a_digest_longer_than_its_bound_is_not_read() {
    assert_eq!(check(SHA_256, BODY, SHA_256.len()), Ok(Hash::Sha256));
    assert_eq!(
        check(SHA_256, BODY, SHA_256.len() - 1),
        Err(DigestError::TooLong {
            most: SHA_256.len() - 1
        })
    );
}

#[test]
fn every_reason_has_a_name_and_a_sentence() {
    for (refused, name, sentence) in [
        (
            DigestError::TooLong { most: 9 },
            "too_long",
            "the digest field is longer than 9 bytes",
        ),
        (
            DigestError::TooLong { most: 1 },
            "too_long",
            "the digest field is longer than 1 byte",
        ),
        (
            DigestError::Malformed,
            "malformed",
            "the digest field is not a dictionary of digests",
        ),
        (
            DigestError::Unknown,
            "unknown",
            "the digest field names no algorithm that is checked",
        ),
        (
            DigestError::Mismatch { hash: Hash::Sha512 },
            "mismatch",
            "the sha-512 digest is not the body's",
        ),
    ] {
        assert_eq!(refused.kind(), name);
        assert_eq!(refused.to_string(), sentence);
    }
}

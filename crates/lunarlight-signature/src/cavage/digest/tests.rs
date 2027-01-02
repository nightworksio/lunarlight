//! The `Digest` header written and checked.

use super::*;

const BODY: &[u8] = b"{\"hello\": \"world\"}\n";

#[test]
fn a_body_s_digest_is_its_hash_in_base64_after_the_algorithm_s_name() {
    assert_eq!(
        field(Hash::Sha256, BODY),
        "SHA-256=RK/0qy18MlBSVnWgjwz6lZEWjP/lF5HF9bvEF8FabDg="
    );
    assert_eq!(
        field(Hash::Sha512, BODY),
        "SHA-512=YMAam51Jz/jOATT6/zvHrLVgOYTGFy1d6GJiOHTohq4yP+pgk4vf2aCsyRZOtw8MjkM7iw7yZ/WkppmM44T3qg=="
    );
    assert_eq!(DIGEST, "digest");
    assert_eq!(
        field(Hash::Sha256, crate::cavage::tests::BODY),
        crate::cavage::tests::DIGEST_SENT
    );
}

#[test]
fn a_digest_names_the_body_it_was_made_of() {
    for hash in [Hash::Sha256, Hash::Sha512] {
        assert_eq!(check(&field(hash, BODY), BODY, 8192), Ok(hash));
    }
    let sha256 = field(Hash::Sha256, BODY);
    let sha512 = field(Hash::Sha512, BODY);
    // The algorithm's name is read in any case, and others are passed
    // over.
    assert_eq!(
        check(&sha256.replace("SHA-256", "sha-256"), BODY, 8192),
        Ok(Hash::Sha256)
    );
    assert_eq!(
        check(&format!("MD5=abc,\t{sha512} , {sha256}"), BODY, 8192),
        Ok(Hash::Sha512)
    );
    assert_eq!(
        check(&format!("{sha256},{sha512}"), BODY, 8192),
        Ok(Hash::Sha256)
    );
}

#[test]
fn a_digest_of_another_body_or_of_no_known_algorithm_names_nothing() {
    let sha256 = field(Hash::Sha256, BODY);
    for (written, refused) in [
        (
            field(Hash::Sha256, b"other"),
            DigestError::Mismatch { hash: Hash::Sha256 },
        ),
        (
            format!("{sha256}, {}", field(Hash::Sha512, b"other")),
            DigestError::Mismatch { hash: Hash::Sha512 },
        ),
        (
            // A digest cut short is another digest.
            "SHA-256=RK/0qy18MlBSVnWgjwz6lZEWjP/lF5HF9bvEF8FabA==".to_owned(),
            DigestError::Mismatch { hash: Hash::Sha256 },
        ),
        ("MD5=abc".to_owned(), DigestError::Unknown),
        ("SHA-1=abc, unixsum=1".to_owned(), DigestError::Unknown),
        (String::new(), DigestError::Malformed),
        ("SHA-256".to_owned(), DigestError::Malformed),
        (format!("{sha256},"), DigestError::Malformed),
        ("SHA-256=!!".to_owned(), DigestError::Malformed),
        (
            "SHA-256=RK/0qy18MlBSVnWgjwz6lZEWjP/lF5HF9bvEF8FabDg".to_owned(),
            DigestError::Malformed,
        ),
        (format!("{sha256}, SHA-512=x"), DigestError::Malformed),
    ] {
        assert_eq!(check(&written, BODY, 8192), Err(refused), "{written}");
    }
}

#[test]
fn a_digest_longer_than_its_bound_is_not_read() {
    let written = field(Hash::Sha256, BODY);
    assert_eq!(check(&written, BODY, written.len()), Ok(Hash::Sha256));
    assert_eq!(
        check(&written, BODY, written.len() - 1),
        Err(DigestError::TooLong {
            most: written.len() - 1
        })
    );
}

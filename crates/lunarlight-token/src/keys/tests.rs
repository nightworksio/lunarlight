use super::*;
use crate::testing::{ed25519_private, ed25519_public, key, p256_private, p256_public, shared};

fn kind<T>(made: Result<T, Error>) -> &'static str {
    made.err().map_or("made", |error| error.kind())
}

#[test]
fn a_key_id_is_a_name_a_token_carries() {
    for id in ["k1", "2026-12", "A_b-C", &"k".repeat(64)] {
        assert_eq!(kind(Signing::hmac(id, key())), "made", "{id}");
        assert_eq!(kind(Keys::new().hmac(id, key())), "made", "{id}");
    }
    for id in ["", "k.1", "k 1", "ké", &"k".repeat(65)] {
        assert_eq!(kind(Signing::hmac(id, key())), "bad_key_id", "{id}");
        assert_eq!(kind(Signing::ed25519(id, ed25519_private())), "bad_key_id");
        assert_eq!(kind(Keys::new().hmac(id, key())), "bad_key_id", "{id}");
        assert_eq!(
            kind(Keys::new().ed25519(id, ed25519_public())),
            "bad_key_id"
        );
    }
}

#[test]
fn no_two_keys_have_one_id() {
    let keys = Keys::new().hmac("k1", key()).unwrap();
    assert_eq!(kind(keys.clone().hmac("k1", shared(8, 32))), "bad_key_id");
    assert_eq!(
        kind(keys.clone().ed25519("k1", ed25519_public())),
        "bad_key_id"
    );
    let keys = keys.ed25519("e1", ed25519_public()).unwrap();
    assert_eq!(keys.ids().collect::<Vec<_>>(), ["k1", "e1"]);
    assert_eq!(keys.len(), 2);
    assert!(!keys.is_empty());
    assert!(Keys::new().is_empty());
    assert_eq!(Keys::default().len(), 0);
}

#[test]
fn a_shared_key_shorter_than_32_bytes_signs_and_reads_nothing() {
    assert_eq!(kind(Signing::hmac("k1", shared(7, 31))), "weak_key");
    assert_eq!(kind(Keys::new().hmac("k1", shared(7, 31))), "weak_key");
    assert_eq!(kind(Signing::hmac("k1", shared(7, 32))), "made");
    assert_eq!(kind(Keys::new().hmac("k1", shared(7, 32))), "made");
}

#[test]
fn an_ed25519_key_is_one_of_that_kind() {
    assert_eq!(kind(Signing::ed25519("e1", p256_private())), "wrong_key");
    assert_eq!(kind(Keys::new().ed25519("e1", p256_public())), "wrong_key");
    let signing = Signing::ed25519("e1", ed25519_private()).unwrap();
    assert_eq!(signing.id(), "e1");
    assert_eq!(signing.signer().0, Algorithm::Ed25519);
}

#[test]
fn a_key_is_read_by_its_id_with_its_own_algorithm() {
    let keys = Keys::new()
        .hmac("k1", key())
        .unwrap()
        .ed25519("e1", ed25519_public())
        .unwrap();
    let (algorithm, _, length) = keys.reader("k1").unwrap();
    assert_eq!((algorithm, length), (Algorithm::HmacSha256, 32));
    let (algorithm, _, length) = keys.reader("e1").unwrap();
    assert_eq!((algorithm, length), (Algorithm::Ed25519, 64));
    assert!(keys.reader("k2").is_none());
}

#[test]
fn no_key_is_ever_printed() {
    let signing = Signing::hmac("k1", key()).unwrap();
    assert_eq!(
        format!("{signing:?}"),
        "Signing { id: \"k1\", algorithm: HmacSha256, .. }"
    );
    let signing = Signing::ed25519("e1", ed25519_private()).unwrap();
    assert_eq!(
        format!("{signing:?}"),
        "Signing { id: \"e1\", algorithm: Ed25519, .. }"
    );
    let keys = Keys::new()
        .hmac("k1", key())
        .unwrap()
        .ed25519("e1", ed25519_public())
        .unwrap();
    assert_eq!(format!("{keys:?}"), "{\"k1\": HmacSha256, \"e1\": Ed25519}");
}

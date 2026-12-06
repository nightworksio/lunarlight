use lunarlight_secret::Secret;

use super::*;
use crate::testing::ready;

fn key(text: &str) -> SharedKey {
    SharedKey::from_text(&Secret::named("APP", text.to_owned())).unwrap()
}

/// `ghs_minted` sealed by Web Crypto under the key `the App's key` for
/// `token`, bound to `bound`, its nonce the bytes 0 to 11.
const SEALED_ON_THE_WEB: &str =
    "000102030405060708090a0b47ec349fd84f0dda1c482d086372fa4ec7df8ddeac7f830d93c1";

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
        .collect()
}

#[test]
fn a_sealed_value_opens_only_under_its_key_purpose_and_bound_data_unchanged() {
    let ring = Ring::new();
    let key = key("the App's key");
    let token = Sealing::new("token", b"bound");
    let sealed = ready(ring.seal(&key, token, b"ghs_minted")).unwrap();
    assert_eq!(sealed.len(), NONCE_LENGTH + 10 + TAG_LENGTH);
    assert_eq!(sealed.capacity(), sealed.len());
    assert_ne!(
        ready(ring.seal(&key, token, b"ghs_minted")).unwrap(),
        sealed,
        "a fresh nonce"
    );
    let opened = ready(ring.open(&key, token, &sealed)).unwrap();
    assert_eq!(opened.expose().as_slice(), b"ghs_minted");
    assert_eq!(opened.name(), None);
    let refused = Err(CryptoError::Unsealed {
        name: Some("APP".to_owned()),
    });
    let open = |key: &SharedKey, sealing, sealed: &[u8]| {
        ready(ring.open(key, sealing, sealed)).map(|plain| plain.expose().clone())
    };
    assert_eq!(
        open(&key, Sealing::new("other", b"bound"), &sealed),
        refused
    );
    assert_eq!(
        open(&key, Sealing::new("token", b"other"), &sealed),
        refused
    );
    assert_eq!(open(&self::key("another key"), token, &sealed), refused);
    for at in [0, NONCE_LENGTH, sealed.len() - 1] {
        let mut changed = sealed.clone();
        changed[at] ^= 1;
        assert_eq!(open(&key, token, &changed), refused, "{at}");
    }
    assert_eq!(
        open(&key, token, &sealed[..NONCE_LENGTH + TAG_LENGTH - 1]),
        refused
    );
    assert_eq!(open(&key, token, &sealed[..NONCE_LENGTH - 1]), refused);
}

#[test]
fn a_value_sealed_by_web_crypto_opens_here() {
    let opened = ready(Ring::new().open(
        &key("the App's key"),
        Sealing::new("token", b"bound"),
        &unhex(SEALED_ON_THE_WEB),
    ))
    .unwrap();
    assert_eq!(opened.expose().as_slice(), b"ghs_minted");
}

#[test]
fn nothing_sealed_is_a_nonce_and_a_tag() {
    let ring = Ring::new();
    let key = key("k");
    let sealing = Sealing::new("", b"");
    let sealed = ready(ring.seal(&key, sealing, b"")).unwrap();
    assert_eq!(sealed.len(), NONCE_LENGTH + TAG_LENGTH);
    assert_eq!(
        ready(ring.open(&key, sealing, &sealed))
            .unwrap()
            .expose()
            .len(),
        0
    );
}

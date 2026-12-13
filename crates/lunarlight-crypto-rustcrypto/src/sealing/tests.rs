use lunarlight_secret::Secret;
use lunarlight_testkit::vectors::{hex, unhex};
use lunarlight_testkit::{FakeRandom, answered};

use super::*;
use crate::testing::pure;

fn key(text: &str) -> SharedKey {
    SharedKey::from_text(&Secret::named("APP", text.to_owned())).unwrap()
}

/// `ghs_minted` sealed by Web Crypto under the key `the App's key` for
/// `token`, bound to `bound`, its nonce the bytes 0 to 11.
const SEALED_ON_THE_WEB: &str =
    "000102030405060708090a0b47ec349fd84f0dda1c482d086372fa4ec7df8ddeac7f830d93c1";

#[test]
fn a_sealed_value_opens_only_under_its_key_purpose_and_bound_data_unchanged() {
    let pure = pure();
    let key = key("the App's key");
    let token = Sealing::new("token", b"bound");
    let sealed = pure.sealed(&key, token, b"ghs_minted").unwrap();
    assert_eq!(sealed.len(), NONCE_LENGTH + 10 + TAG_LENGTH);
    assert_eq!(sealed.capacity(), sealed.len());
    assert_ne!(
        pure.sealed(&key, token, b"ghs_minted").unwrap(),
        sealed,
        "a fresh nonce"
    );
    let opened = pure.opened(&key, token, &sealed).unwrap();
    assert_eq!(opened.expose().as_slice(), b"ghs_minted");
    assert_eq!(opened.name(), None);
    let refused = Err(CryptoError::Unsealed {
        name: Some("APP".to_owned()),
    });
    let open = |key: &SharedKey, sealing, sealed: &[u8]| {
        pure.opened(key, sealing, sealed)
            .map(|plain| plain.expose().clone())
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
    assert_eq!(open(&key, token, &[]), refused);
}

#[test]
fn a_value_is_sealed_as_web_crypto_seals_it_and_one_it_sealed_opens_here() {
    let nonce: Vec<u8> = (0..12).collect();
    let chosen = RustCrypto::new(FakeRandom::of(nonce));
    let key = key("the App's key");
    let token = Sealing::new("token", b"bound");
    let sealed = chosen.sealed(&key, token, b"ghs_minted").unwrap();
    assert_eq!(hex(&sealed), SEALED_ON_THE_WEB);
    let opened = chosen
        .opened(&key, token, &unhex(SEALED_ON_THE_WEB).unwrap())
        .unwrap();
    assert_eq!(opened.expose().as_slice(), b"ghs_minted");
}

#[test]
fn nothing_is_sealed_without_a_whole_nonce_of_random_bytes() {
    let short = RustCrypto::new(FakeRandom::of(vec![0; NONCE_LENGTH - 1]));
    assert_eq!(
        short.sealed(&key("k"), Sealing::new("p", b""), b"plain"),
        Err(CryptoError::Unsealable {
            name: Some("APP".to_owned())
        })
    );
    let unnamed = SharedKey::new(Secret::new(vec![1])).unwrap();
    assert_eq!(
        short.sealed(&unnamed, Sealing::new("p", b""), b"plain"),
        Err(CryptoError::Unsealable { name: None })
    );
    assert_eq!(
        short
            .opened(&unnamed, Sealing::new("p", b""), &[0; 40])
            .map(drop),
        Err(CryptoError::Unsealed { name: None })
    );
}

#[test]
fn nothing_sealed_is_a_nonce_and_a_tag() {
    let pure = pure();
    let key = key("k");
    let sealing = Sealing::new("", b"");
    let sealed = pure.sealed(&key, sealing, b"").unwrap();
    assert_eq!(sealed.len(), NONCE_LENGTH + TAG_LENGTH);
    assert_eq!(
        pure.opened(&key, sealing, &sealed).unwrap().expose().len(),
        0
    );
}

#[test]
fn the_port_answers_what_the_plain_methods_answer() {
    let nonce: Vec<u8> = (0..24).collect();
    let chosen = RustCrypto::new(FakeRandom::of(nonce));
    let key = key("the App's key");
    let token = Sealing::new("token", b"bound");
    let sealed = answered(chosen.seal(&key, token, b"ghs_minted"))
        .unwrap()
        .unwrap();
    assert_eq!(hex(&sealed), SEALED_ON_THE_WEB);
    let opened = answered(chosen.open(&key, token, &sealed))
        .unwrap()
        .unwrap();
    assert_eq!(opened.expose().as_slice(), b"ghs_minted");
    assert_eq!(KEY_LENGTH, 32);
}

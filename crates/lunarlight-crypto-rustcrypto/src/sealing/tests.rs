use lunarlight_crypto::Sealer as _;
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

/// `ghs_minted` sealed with ChaCha20-Poly1305 by libsodium, under the key
/// HKDF-SHA256 derives from `the App's key` with the info `token`, a zero
/// byte and `ChaCha20-Poly1305`, which libsodium's and OpenSSL's HKDF both
/// derive as `a7e55db1…1c8268ce`, bound to `bound`, its nonce the bytes 0
/// to 11.
const SEALED_WITH_CHACHA: &str =
    "000102030405060708090a0b2331508903256f5fb85b5c636dc3de7b469c366cbebcb3b0f60f";

#[test]
fn a_value_is_sealed_with_chacha20_poly1305_as_libsodium_seals_it() {
    let nonce: Vec<u8> = (0..12).collect();
    let chosen = RustCrypto::new(FakeRandom::of(nonce));
    let key = key("the App's key");
    let token = Sealing::new("token", b"bound").with_cipher(Cipher::ChaCha20Poly1305);
    let sealed = chosen.sealed(&key, token, b"ghs_minted").unwrap();
    assert_eq!(hex(&sealed), SEALED_WITH_CHACHA);
    let opened = chosen.opened(&key, token, &sealed).unwrap();
    assert_eq!(opened.expose().as_slice(), b"ghs_minted");
}

#[test]
fn a_value_opens_only_with_the_cipher_it_was_sealed_with() {
    let pure = pure();
    let key = key("the App's key");
    let aes = Sealing::new("token", b"bound");
    let chacha = aes.with_cipher(Cipher::ChaCha20Poly1305);
    let refused = Err(CryptoError::Unsealed {
        name: Some("APP".to_owned()),
    });
    for (with, other) in [(aes, chacha), (chacha, aes)] {
        let sealed = pure.sealed(&key, with, b"ghs_minted").unwrap();
        assert_eq!(sealed.len(), NONCE_LENGTH + 10 + TAG_LENGTH);
        assert_eq!(
            pure.opened(&key, with, &sealed)
                .unwrap()
                .expose()
                .as_slice(),
            b"ghs_minted"
        );
        assert_eq!(pure.opened(&key, other, &sealed).map(drop), refused);
        for at in [0, NONCE_LENGTH, sealed.len() - 1] {
            let mut changed = sealed.clone();
            changed[at] ^= 1;
            assert_eq!(pure.opened(&key, with, &changed).map(drop), refused);
        }
        assert_eq!(
            pure.opened(&key, with, &sealed[..NONCE_LENGTH + TAG_LENGTH - 1])
                .map(drop),
            refused
        );
    }
}

/// RFC 8439's own example of its AEAD (section 2.8.2), so the cipher a
/// value is sealed with is the one the RFC defines.
#[test]
fn chacha20_poly1305_is_rfc_8439_s() {
    let key: Vec<u8> = (0x80..=0x9f).collect();
    let nonce = unhex("070000004041424344454647").unwrap();
    let bound = unhex("50515253c0c1c2c3c4c5c6c7").unwrap();
    let plain = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
    let mut buffer = plain.to_vec();
    let cipher = ChaCha20Poly1305::new_from_slice(&key).unwrap();
    let nonce: &Nonce<ChaCha20Poly1305> = nonce.as_slice().try_into().unwrap();
    let tag = cipher
        .encrypt_inout_detached(nonce, &bound, InOutBuf::from(buffer.as_mut_slice()))
        .unwrap();
    assert_eq!(
        hex(&buffer),
        "d31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d63dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b3692ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc3ff4def08e4b7a9de576d26586cec64b6116"
    );
    assert_eq!(hex(&tag), "1ae10b594f09e26a7e902ecbd0600691");
}

//! Every key reader of `lunarlight_crypto` answers any bytes with a key or a
//! `KeyError`, and never stops the process: a key is often handed in by
//! someone else, and a JWK set is fetched from a stranger.
//!
//! The first byte chooses the reader. A key that is read is written back in
//! each form it has and read again, which must give the same key: what is
//! read and what is written agree, whatever the input.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::{Jwk, JwkSet, Limits, PrivateKey, PublicKey};
use lunarlight_secret::Secret;

/// Limits a short input reaches.
const TIGHT: Limits = Limits {
    bytes: 4096,
    keys: 3,
};

fuzz_target!(|data: &[u8]| {
    let Some((&choice, bytes)) = data.split_first() else {
        return;
    };
    let text = String::from_utf8_lossy(bytes);
    match choice % 9 {
        0 => public(PublicKey::from_spki(bytes)),
        1 => public(PublicKey::from_pkcs1(bytes)),
        2 => public(PublicKey::from_pem(&text)),
        3 => private(PrivateKey::from_pkcs8(Secret::new(bytes.to_vec()))),
        4 => private(PrivateKey::from_pkcs1(&Secret::new(bytes.to_vec()))),
        5 => private(PrivateKey::from_pem(&Secret::new(text.into_owned()))),
        6 => jwk(Jwk::read(bytes)),
        7 => set(JwkSet::read(bytes)),
        _ => set(JwkSet::read_within(bytes, TIGHT)),
    }
});

/// A public key read, written back as each of its forms and read again.
fn public(read: Result<PublicKey, lunarlight_crypto::KeyError>) {
    let key = match read {
        Ok(key) => key,
        Err(error) => return drop(error.to_string()),
    };
    assert_eq!(PublicKey::from_spki(&key.to_spki()).ok(), Some(key.clone()));
    assert_eq!(PublicKey::from_pem(&key.to_pem()).ok(), Some(key.clone()));
    if let Some(pkcs1) = key.to_pkcs1() {
        assert_eq!(PublicKey::from_pkcs1(&pkcs1).ok(), Some(key.clone()));
    }
    let again = Jwk::read(key.to_jwk().as_bytes()).ok();
    assert_eq!(again.as_ref().and_then(Jwk::public), Some(&key));
    drop(format!("{key:?} {}", key.bits()));
}

/// A private key read, written back as PEM and read again.
fn private(read: Result<PrivateKey, lunarlight_crypto::KeyError>) {
    let key = match read {
        Ok(key) => key,
        Err(error) => return drop(error.to_string()),
    };
    let again = PrivateKey::from_pem(&key.to_pem()).ok();
    assert_eq!(
        again.as_ref().map(|again| again.pkcs8_der().expose()),
        Some(key.pkcs8_der().expose())
    );
    assert_eq!(again.map(|again| again.kind()), Some(key.kind()));
    drop(format!("{key:?} {key}"));
}

/// A JWK read, its public key written back and read again.
fn jwk(read: Result<Jwk, lunarlight_crypto::KeyError>) {
    let key = match read {
        Ok(key) => key,
        Err(error) => return drop(error.to_string()),
    };
    if let Some(public) = key.public() {
        self::public(Ok(public.clone()));
    }
    if let Some(private) = key.private() {
        self::private(Ok(private.clone()));
    }
    drop(format!("{key:?} {:?}", key.verifying()));
}

/// A JWK set read, each of its keys as a JWK is.
fn set(read: Result<JwkSet, lunarlight_crypto::KeyError>) {
    let set = match read {
        Ok(set) => set,
        Err(error) => return drop(error.to_string()),
    };
    for key in &set {
        jwk(Ok(key.clone()));
        if let Some(id) = key.id() {
            assert!(set.find(id).is_some());
        }
    }
    std::hint::black_box(set.skipped());
}

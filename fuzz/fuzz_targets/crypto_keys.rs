//! Every key reader of `lunarlight_crypto` answers any bytes with a key or a
//! `KeyError`, and never stops the process: a key is often handed in by
//! someone else, and a JWK set is fetched from a stranger. So does the
//! reader of a signed token, which anyone can present.
//!
//! The first byte chooses the reader. A key that is read is written back in
//! each form it has and read again, which must give the same key: what is
//! read and what is written agree, whatever the input. A COSE key is read
//! from the start of the bytes, and the same key from those it says it
//! took alone. A certificate that is read is read again from the bytes it
//! says it was read from, to the same certificate. A PEM block that is read
//! is written again and read back to the same block, and each DER element
//! in it the reader hands out is written by the writers to the bytes it was
//! read from, as DER gives each value one spelling.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::der::{self, Reader};
use lunarlight_crypto::jws::{Compact, JwsError};
use lunarlight_crypto::pem::{self, PemError};
use lunarlight_crypto::x509::{Certificate, Reading, X509Error};
use lunarlight_crypto::{Algorithm, Jwk, JwkSet, Limits, PrivateKey, PublicKey};
use lunarlight_secret::Secret;

/// Limits a short input reaches.
const TIGHT: Limits = Limits::new().bytes(4096).keys(3);

fuzz_target!(|data: &[u8]| {
    let Some((&choice, bytes)) = data.split_first() else {
        return;
    };
    let text = String::from_utf8_lossy(bytes);
    match choice % 13 {
        0 => public(PublicKey::from_spki(bytes)),
        1 => public(PublicKey::from_pkcs1(bytes)),
        2 => public(PublicKey::from_pem(&text)),
        3 => private(PrivateKey::from_pkcs8(Secret::new(bytes.to_vec()))),
        4 => private(PrivateKey::from_pkcs1(&Secret::new(bytes.to_vec()))),
        5 => private(PrivateKey::from_pem(&Secret::new(text.into_owned()))),
        6 => jwk(Jwk::read(bytes)),
        7 => set(JwkSet::read(bytes)),
        8 => set(JwkSet::read_within(bytes, TIGHT)),
        9 => cose(bytes),
        10 => certificate(bytes),
        11 => block(&text),
        _ => token(&text),
    }
});

/// A PEM block read, written again and read back, and each element of its
/// DER written again to the bytes it was read from.
fn block(text: &str) {
    let read = match pem::unarmour(text) {
        Ok(read) => read,
        Err(error) => return drop((error.to_string(), PemError::kind(error))),
    };
    let written = pem::armour(read.label(), read.der()).unwrap();
    assert_eq!(pem::unarmour(&written).as_ref(), Ok(&read));
    let mut reader = Reader::new(read.der());
    while let Some(element) = reader.any() {
        assert_eq!(
            der::write(element.tag(), &[element.content()]),
            element.encoded()
        );
    }
}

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
    // An ML-DSA key has no JWK.
    if let Some(jwk) = key.to_jwk() {
        let again = Jwk::read(jwk.as_bytes()).ok();
        assert_eq!(again.as_ref().and_then(Jwk::public), Some(&key));
    }
    drop(format!("{key:?} {}", key.bits()));
}

/// A COSE key read from the start of `bytes`: its algorithm fits it, and
/// the bytes it took hold it alone.
fn cose(bytes: &[u8]) {
    let read = match PublicKey::from_cose(bytes) {
        Ok(read) => read,
        Err(error) => return drop(error.to_string()),
    };
    assert!(read.length() <= bytes.len());
    assert!(read.algorithm().fits(read.key().kind()));
    let alone = bytes.get(..read.length()).map(PublicKey::from_cose);
    assert_eq!(alone, Some(Ok(read.clone())));
    public(Ok(read.into_key()));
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

/// A token read: what it signs is where it starts, and no key is found in a
/// set that holds none.
fn token(text: &str) {
    let token = match Compact::read(text) {
        Ok(token) => token,
        Err(error) => return drop(error.to_string()),
    };
    assert!(text.starts_with(token.signing_input()));
    if let Ok(algorithm) = token.algorithm(&Algorithm::ALL) {
        let none = JwkSet::default();
        let found = token.key(&none, algorithm).map(Jwk::id);
        assert_eq!(found, Err(JwsError::UnknownKey));
    }
    drop(token.certificates().map_err(|error| error.to_string()));
    drop(format!("{token:?} {}", token.payload().len()));
}

fn certificate(bytes: &[u8]) {
    let strictly = Certificate::read_as(bytes, Reading::Strict);
    let read = match Certificate::read(bytes) {
        Ok(read) => read,
        Err(error) => {
            // What a lenient reading refuses, a strict one refuses too.
            assert!(strictly.is_err());
            return drop(error.to_string());
        }
    };
    assert_eq!(read.der(), bytes);
    assert_eq!(Certificate::read(read.der()).as_ref(), Ok(&read));
    // A strict reading reads the same certificate, or refuses one of the two
    // things a lenient one takes, a negative serial number asked of first.
    match strictly {
        Ok(strict) => assert_eq!(strict, read),
        Err(X509Error::NegativeSerial) => assert!(read.negative_serial()),
        Err(error) => assert_eq!(
            (error, read.negative_serial()),
            (X509Error::NullParameters, false)
        ),
    }
    let serial = read.serial();
    assert!(serial.len() <= 20 && serial.first().is_some_and(|first| *first != 0));
    assert!(read.version() == 1 || read.version() == 3);
    let signed = read.signed_with(read.key());
    assert!(signed.is_none_or(|algorithm| algorithm.key() == read.key().kind()));
    assert!(read.purposes().is_none_or(|named| !named.is_empty()));
    let held = read.basic_constraints();
    assert!(held.is_none_or(|held| held.authority() || held.longest_path().is_none()));
}

//! `RustCrypto::unbundled` reads any bytes as a PKCS#12 bundle or refuses
//! them by a kind, within its bounds, and never stops the process: a bundle
//! is often handed in by someone else.
//!
//! The first byte chooses what the rest is: the bundle whole, or what a
//! bundle under the empty password holds, which the target writes around it
//! with a MAC that holds, so that the readers past the MAC are reached. A
//! bundle that is read holds its key's own certificate first.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::der::{self, Tag};
use lunarlight_crypto::{Hash, SharedKey, hmac};
use lunarlight_crypto_rustcrypto::{
    MOST_PKCS12_BAGS, OldAlgorithm, RustCrypto, UnbundleError, Unbundling,
};
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;

/// The contents of the object identifiers of `data` and of SHA-256.
const DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x01];
const SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];

const EVERY: [OldAlgorithm; 3] = [
    OldAlgorithm::Sha1,
    OldAlgorithm::TripleDes,
    OldAlgorithm::Rc2,
];

fuzz_target!(|data: &[u8]| {
    let Some((&choice, bytes)) = data.split_first() else {
        return;
    };
    let bundle = match choice % 3 {
        0 => bytes.to_vec(),
        1 => bundled(bytes),
        _ => bundled(&der::write(Tag::SEQUENCE, &[&content(bytes)])),
    };
    let bundle = Secret::named("BUNDLE", bundle);
    let password = Secret::new(String::new());
    let crypto = RustCrypto::new(FakeRandom::seeded(1));
    // Few enough iterations that an input is read many times a second.
    let reading = Unbundling::new(&password).within(100);
    let read = match crypto.unbundled(&bundle, &reading.allowing(&EVERY)) {
        Ok(read) => read,
        Err(error) => {
            if choice % 3 != 0 {
                assert_ne!(error, UnbundleError::WrongPassword);
                assert_ne!(error, UnbundleError::Unauthenticated);
            }
            return drop((error.kind(), error.to_string()));
        }
    };
    assert!(read.certificates().len() <= MOST_PKCS12_BAGS);
    if let Some(key) = read.key() {
        assert_eq!(key.name(), Some("BUNDLE"));
        if let Some(own) = read.certificates().first() {
            assert_eq!(&crypto.public_half(key).unwrap(), own.key());
        }
    }
    drop(format!("{read:?}"));
    // Read under no old algorithm, it is the same or refused for one.
    match crypto.unbundled(&bundle, &reading) {
        Ok(again) => assert_eq!(again.certificates(), read.certificates()),
        Err(error) => assert!(matches!(error, UnbundleError::OldAlgorithm(_))),
    }
});

/// A `ContentInfo` of `data` around the `OCTET STRING` of `held`.
fn content(held: &[u8]) -> Vec<u8> {
    let octets = der::write(Tag::OCTET_STRING, &[held]);
    der::write(
        Tag::SEQUENCE,
        &[
            &der::write(Tag::OID, &[DATA]),
            &der::write(Tag::explicit(0), &[&octets]),
        ],
    )
}

/// The bundle that holds `safe`, its MAC taken under the empty password
/// with no salt and one iteration of SHA-256: the key RFC 7292 derives is
/// then the hash of a block of threes and one of zeros.
fn bundled(safe: &[u8]) -> Vec<u8> {
    let key = Hash::Sha256.digest(&[[3; 64], [0; 64]].concat());
    let key = SharedKey::new(Secret::new(key)).unwrap();
    let tag = der::write(Tag::OCTET_STRING, &[&hmac(&key, Hash::Sha256, safe)]);
    let algorithm = der::write(Tag::SEQUENCE, &[&der::write(Tag::OID, &[SHA256])]);
    let mac = der::write(
        Tag::SEQUENCE,
        &[
            &der::write(Tag::SEQUENCE, &[&algorithm, &tag]),
            &der::write(Tag::OCTET_STRING, &[]),
        ],
    );
    der::write(Tag::SEQUENCE, &[&der::integer(&[3]), &content(safe), &mac])
}

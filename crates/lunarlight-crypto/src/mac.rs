//! An HMAC (RFC 2104) computed in place, with no port and no runtime.
//!
//! An HMAC has one answer for its key, its hash and its message, which
//! every library gives, so it is computed here over the hashes [`Hash`]
//! computes, for the caller that seals a record where no runtime runs: a
//! component with no executor, or code that is not asynchronous. The
//! [`Signer`](crate::Signer) and [`Verifier`](crate::Verifier) ports carry
//! HMAC too, for the caller that signs with whatever key it is handed, and
//! the implementation in pure Rust computes its HMACs here.
//!
//! RFC 2104 is two hashes: of the key padded to the hash's block and
//! masked with `0x36`, then the message; and of the key masked with `0x5c`,
//! then the first hash. A key longer than the block is hashed first.

use sha1::Sha1;
use sha2::{Digest as _, Sha256, Sha384, Sha512};
use zeroize::Zeroizing;

use crate::{Hash, SharedKey};

/// What the key is masked with before the message.
const INNER: u8 = 0x36;

/// What the key is masked with before the inner hash.
const OUTER: u8 = 0x5c;

/// How many bytes `hash` hashes at a time, which a key is padded to.
const fn block(hash: Hash) -> usize {
    match hash {
        Hash::Sha1 | Hash::Sha256 => 64,
        Hash::Sha384 | Hash::Sha512 => 128,
    }
}

/// The HMAC of `message` under `key`, over `hash`: as many bytes as the
/// hash's digest ([`Hash::length`]).
///
/// SHA-1 is among the hashes for the senders that still sign with it: an
/// HMAC over SHA-1 stands where SHA-1's collisions do not reach, but what
/// is new is signed over SHA-256 or longer.
///
/// ```
/// use lunarlight_crypto::{Hash, SharedKey, hmac, hmac_holds};
/// use lunarlight_secret::Secret;
///
/// let key = SharedKey::new(Secret::named("RECORD_KEY", b"key".to_vec())).unwrap();
/// let tag = hmac(&key, Hash::Sha256, b"a record");
/// assert_eq!(tag.len(), 32);
/// assert!(hmac_holds(&key, Hash::Sha256, b"a record", &tag));
/// assert!(!hmac_holds(&key, Hash::Sha256, b"another record", &tag));
/// ```
#[must_use]
pub fn hmac(key: &SharedKey, hash: Hash, message: &[u8]) -> Vec<u8> {
    let key = key.secret().expose();
    // The key padded with zeros to the block, or its hash where it is
    // longer, zeroed once it is done with, as each masked copy is.
    let mut padded = Zeroizing::new(vec![0; block(hash)]);
    let hashed = Zeroizing::new(hash.digest(key));
    let source = if key.len() > padded.len() {
        hashed.as_slice()
    } else {
        key
    };
    for (pad, byte) in padded.iter_mut().zip(source) {
        *pad = *byte;
    }
    let masked = |mask: u8| -> Zeroizing<Vec<u8>> {
        Zeroizing::new(padded.iter().map(|byte| byte ^ mask).collect())
    };
    let (inner, outer) = (masked(INNER), masked(OUTER));
    /// The two hashes over the hash `$hash`.
    macro_rules! over {
        ($hash:ty) => {{
            let first = <$hash>::new()
                .chain_update(inner.as_slice())
                .chain_update(message)
                .finalize();
            <$hash>::new()
                .chain_update(outer.as_slice())
                .chain_update(first)
                .finalize()
                .to_vec()
        }};
    }
    match hash {
        Hash::Sha1 => over!(Sha1),
        Hash::Sha256 => over!(Sha256),
        Hash::Sha384 => over!(Sha384),
        Hash::Sha512 => over!(Sha512),
    }
}

/// Whether `tag` is the HMAC of `message` under `key` over `hash`,
/// compared in time that says nothing of where the two differ: a tag
/// compared byte by byte until the first that differs tells whoever times
/// it how much of a forged one is right. A tag of another length is not
/// the HMAC; the length of an HMAC is no secret.
#[must_use]
pub fn hmac_holds(key: &SharedKey, hash: Hash, message: &[u8], tag: &[u8]) -> bool {
    let made = hmac(key, hash, message);
    if made.len() != tag.len() {
        return false;
    }
    // Every byte is read, whatever the first that differs, and the
    // compiler is kept from cutting the fold short.
    let differs = made
        .iter()
        .zip(tag)
        .fold(0, |differs, (made, held)| differs | (made ^ held));
    std::hint::black_box(differs) == 0
}

#[cfg(test)]
mod tests;

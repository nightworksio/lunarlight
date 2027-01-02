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
//! It is the `hmac` crate, which pads a key to the hash's block, hashes
//! a longer one first, and compares a tag in constant time.

use ::hmac::{Hmac, KeyInit as _, Mac as _};
use sha1::Sha1;
use sha2::{Sha256, Sha384, Sha512};

use crate::{Hash, SharedKey};

/// Calls `$over!` with the hash type `$hash` names.
macro_rules! over_hash {
    ($hash:expr, $over:ident) => {
        match $hash {
            Hash::Sha1 => $over!(Sha1),
            Hash::Sha256 => $over!(Sha256),
            Hash::Sha384 => $over!(Sha384),
            Hash::Sha512 => $over!(Sha512),
        }
    };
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
    hmac_under(key.secret().expose(), hash, message)
}

/// The HMAC of `message` under the key whose bytes are `key`, over `hash`,
/// as [`hmac`](fn@hmac) computes one: for a key that is itself an HMAC, as each of
/// the keys AWS derives for a day is, and not a secret somebody handed
/// over. A secret is a [`SharedKey`], which is never empty and never shown.
///
/// What it answers is a key where it derives one, and the caller's to wipe.
///
/// ```
/// use lunarlight_crypto::{Hash, hmac_under};
///
/// let day = hmac_under(b"a secret", Hash::Sha256, b"20150830");
/// assert_eq!(hmac_under(&day, Hash::Sha256, b"us-east-1").len(), 32);
/// ```
#[must_use]
pub fn hmac_under(key: &[u8], hash: Hash, message: &[u8]) -> Vec<u8> {
    // A key of any length is one: a longer one than the hash's block is
    // hashed first and a shorter one padded with zeros, so the library
    // refuses none, and the empty answer is never given.
    macro_rules! over {
        ($hash:ty) => {
            Hmac::<$hash>::new_from_slice(key)
                .map(|mac| mac.chain_update(message).finalize().into_bytes().to_vec())
                .unwrap_or_default()
        };
    }
    over_hash!(hash, over)
}

/// Whether `tag` is the HMAC of `message` under `key` over `hash`,
/// compared in time that says nothing of where the two differ: a tag
/// compared byte by byte until the first that differs tells whoever times
/// it how much of a forged one is right. A tag of another length is not
/// the HMAC; the length of an HMAC is no secret.
#[must_use]
pub fn hmac_holds(key: &SharedKey, hash: Hash, message: &[u8], tag: &[u8]) -> bool {
    let key = key.secret().expose();
    macro_rules! over {
        ($hash:ty) => {
            Hmac::<$hash>::new_from_slice(key)
                .is_ok_and(|mac| mac.chain_update(message).verify_slice(tag).is_ok())
        };
    }
    over_hash!(hash, over)
}

#[cfg(test)]
mod tests;

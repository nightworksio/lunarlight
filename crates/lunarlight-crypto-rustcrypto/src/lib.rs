//! The ports of `lunarlight-crypto` carried out in pure Rust, with the
//! `RustCrypto` libraries.
//!
//! [`RustCrypto`] signs, verifies and seals. Nothing in it is C or assembly
//! that a target has to have a compiler for, so it builds wherever a core
//! crate does, `wasm32-unknown-unknown` and `wasm32-wasip2` among them. It
//! has no source of random bytes of its own: a nonce, a salt and the
//! blinding of an RSA signature are drawn from the
//! [`Random`](lunarlight_rand::Random) it is made with, so a Worker hands it
//! the host's and a test hands it bytes it chose. Checking a signature draws
//! nothing, and [`RustCrypto::verifying`] is made with no source at all.
//!
//! Every future it answers with is ready at once, so each port has a plain
//! method beside it, for the caller that is not asynchronous:
//! [`RustCrypto::signed`], [`RustCrypto::public_half`],
//! [`RustCrypto::verified`], [`RustCrypto::sealed`] and
//! [`RustCrypto::opened`].
//!
//! # What it takes, and what it refuses
//!
//! - RSA keys from [`FEWEST_RSA_BITS`] to [`MOST_RSA_BITS`] bits, with an odd
//!   modulus and an odd public exponent from 3 to 2^33 - 1. A key outside that is
//!   [`CryptoError::Refused`](lunarlight_crypto::CryptoError::Refused)
//!   rather than a signature that does not hold. The floor is the caller's
//!   to move, with [`RustCrypto::taking_rsa_from`].
//! - An ECDSA signature is made as RFC 6979 makes it, from the key and the
//!   message alone, so the same two give the same signature.
//! - Ed25519 is checked strictly. A key or a signature's point of small
//!   order, a key that is not written in the one canonical way, and a
//!   signature whose point or scalar is not, are all a signature that does
//!   not hold: each of them lets one signature fit more than one message or
//!   one message have more than one signature.
//! - A private key is read from its PKCS#8 by the library that signs with
//!   it. One that carries a public key that is not its own is refused, and
//!   so is one whose version says it carries a public key and does not.

#![forbid(unsafe_code)]

mod ecdsa;
mod ed25519;
mod random;
mod scheme;
mod sealing;
mod signing;
mod verifying;

use std::collections::BTreeMap;
use std::fmt;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_crypto::PrivateKey;
use rsa::pkcs8::DecodePrivateKey as _;
use sha2::{Digest as _, Sha256};

/// How many parsed RSA keys a [`RustCrypto`] keeps by default.
pub const KEPT: usize = 16;

/// The fewest bits of an RSA modulus a signature is made or checked with,
/// unless [`RustCrypto::taking_rsa_from`] says otherwise.
pub const FEWEST_RSA_BITS: usize = 2048;

/// The most bits of an RSA modulus a signature is made or checked with.
pub const MOST_RSA_BITS: usize = rsa::PublicKey::MAX_SIZE;

/// Signs, verifies and seals in pure Rust.
///
/// `R` is where its random bytes come from. With a
/// [`Random`](lunarlight_rand::Random) it is every port; made by
/// [`RustCrypto::verifying`], with none, it is the
/// [`Verifier`](lunarlight_crypto::Verifier) alone.
///
/// Reading an RSA key is the slow part of signing with one, so the keys it
/// reads are kept, by the SHA-256 of the key's PKCS#8: a key that is
/// replaced is read anew, under whatever name. At most [`KEPT`] are kept, or
/// as many as [`RustCrypto::keeping`] says; when that many are held and
/// another is read, all are let go. Clones share what is kept, and it goes
/// with the last of them.
#[derive(Clone)]
pub struct RustCrypto<R> {
    random: R,
    keys: Arc<Mutex<BTreeMap<[u8; 32], Arc<rsa::PrivateKey>>>>,
    most: usize,
    fewest_rsa_bits: usize,
}

impl RustCrypto<()> {
    /// An implementation that checks signatures and does nothing else, which
    /// is all that needs no random bytes.
    #[must_use]
    pub fn verifying() -> Self {
        Self::new(())
    }
}

impl<R> RustCrypto<R> {
    /// An implementation that draws from `random` and keeps up to [`KEPT`]
    /// parsed RSA keys.
    #[must_use]
    pub fn new(random: R) -> Self {
        Self {
            random,
            keys: Arc::default(),
            most: KEPT,
            fewest_rsa_bits: FEWEST_RSA_BITS,
        }
    }

    /// The same implementation, keeping up to `most` parsed RSA keys; none,
    /// so every signature reads its key again, where `most` is zero.
    #[must_use]
    pub fn keeping(mut self, most: usize) -> Self {
        self.most = most;
        self
    }

    /// The same implementation, taking RSA keys of `bits` bits and more.
    ///
    /// The floor is the caller's because a rule about key sizes is: one that
    /// has promised to take what another verifier takes sets it there. No
    /// key of fewer than 1024 bits is taken whatever is said here.
    #[must_use]
    pub const fn taking_rsa_from(mut self, bits: usize) -> Self {
        self.fewest_rsa_bits = if bits < rsa::PublicKey::MIN_SIZE {
            rsa::PublicKey::MIN_SIZE
        } else {
            bits
        };
        self
    }

    /// The RSA key `key` is, read once and kept. Nothing where the library
    /// refuses it: its numbers do not make a key.
    fn rsa_key(&self, key: &PrivateKey) -> Option<Arc<rsa::PrivateKey>> {
        let der = key.pkcs8_der().expose();
        let held: [u8; 32] = Sha256::digest(der).into();
        let mut keys = self.keys.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(key) = keys.get(&held) {
            return Some(Arc::clone(key));
        }
        let key = Arc::new(rsa::PrivateKey::from_pkcs8_der(der).ok()?);
        if self.most > 0 {
            if keys.len() >= self.most {
                keys.clear();
            }
            keys.insert(held, Arc::clone(&key));
        }
        Some(key)
    }

    /// How many parsed RSA keys are kept.
    fn kept(&self) -> usize {
        self.keys
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// The sizes of RSA key that are taken, in bits.
    const fn rsa_bits(&self) -> RangeInclusive<usize> {
        self.fewest_rsa_bits..=MOST_RSA_BITS
    }
}

/// Shows how many keys are kept and how many may be, and nothing of them or
/// of the source of random bytes.
impl<R> fmt::Debug for RustCrypto<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RustCrypto")
            .field("kept", &self.kept())
            .field("most", &self.most)
            .field("fewest_rsa_bits", &self.fewest_rsa_bits)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

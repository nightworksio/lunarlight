//! The ports of `lunarlight-crypto` carried out with ring.
//!
//! [`Ring`] signs, verifies and seals. It builds natively, and for
//! `wasm32-wasip2` where the C compiler knows that target; ring's own random
//! numbers come from the host through `getrandom`. Every future it answers
//! with is ready at once: ring does its work on the calling thread.
//!
//! RSA keys are taken from 2048 to 8192 bits, which is what ring signs and
//! verifies with; a key outside that range is [`CryptoError::Refused`]
//! rather than a signature that does not hold. An Ed25519 key is read
//! without checking a public key it may carry against its seed, as ring's
//! `from_pkcs8_maybe_unchecked` reads it, since most keys carry none.

#![forbid(unsafe_code)]

mod sealing;
mod signing;
mod verifying;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_crypto::PrivateKey;
use ring::digest::{SHA256, digest};
use ring::rand::SystemRandom;
use ring::signature::RsaKeyPair;

/// How many parsed RSA keys a [`Ring`] keeps by default.
pub const KEPT: usize = 16;

/// Signs, verifies and seals with ring.
///
/// Reading an RSA key is the slow part of signing with one, so the pairs it
/// reads are kept, by the SHA-256 of the key's PKCS#8: a key that is
/// replaced is read anew, under whatever name. At most [`KEPT`] are kept, or
/// as many as [`Ring::keeping`] says; when that many are held and another is
/// read, all are let go. Clones share what is kept, and it goes with the
/// last of them.
#[derive(Clone)]
pub struct Ring {
    pairs: Arc<Mutex<BTreeMap<[u8; 32], Arc<RsaKeyPair>>>>,
    most: usize,
    random: SystemRandom,
}

impl Ring {
    /// An implementation that keeps up to [`KEPT`] parsed RSA keys.
    #[must_use]
    pub fn new() -> Self {
        Self::keeping(KEPT)
    }

    /// An implementation that keeps up to `most` parsed RSA keys; none, so
    /// every signature reads its key again, where `most` is zero.
    #[must_use]
    pub fn keeping(most: usize) -> Self {
        Self {
            pairs: Arc::default(),
            most,
            random: SystemRandom::new(),
        }
    }

    /// The RSA pair `key` is, read once and kept.
    fn rsa_pair(&self, key: &PrivateKey) -> Option<Arc<RsaKeyPair>> {
        let der = key.pkcs8_der().expose();
        let held: [u8; 32] = digest(&SHA256, der).as_ref().try_into().ok()?;
        let mut pairs = self.pairs.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pair) = pairs.get(&held) {
            return Some(Arc::clone(pair));
        }
        let pair = Arc::new(RsaKeyPair::from_pkcs8(der).ok()?);
        if self.most > 0 {
            if pairs.len() >= self.most {
                pairs.clear();
            }
            pairs.insert(held, Arc::clone(&pair));
        }
        Some(pair)
    }

    /// How many parsed RSA keys are kept.
    fn kept(&self) -> usize {
        self.pairs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

impl Default for Ring {
    fn default() -> Self {
        Self::new()
    }
}

/// Shows how many keys are kept and how many may be, and nothing of them.
impl fmt::Debug for Ring {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ring")
            .field("kept", &self.kept())
            .field("most", &self.most)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

//! RSA: the keys a signature is made and checked with, read once and kept,
//! and held to a size.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_crypto::{PrivateKey, PublicKey};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use rsa::BoxedUint;
use rsa::pkcs8::{DecodePrivateKey as _, EncodePrivateKey as _};
use rsa::traits::PublicKeyParts as _;
use sha2::digest::{Digest, FixedOutputReset, const_oid::AssociatedOid};
use sha2::{Sha256, Sha384, Sha512};

use crate::random::{Drawn, Recorded};
use crate::scheme::{self, Hash, Padding};
use crate::{DrawError, RSA_DRAWN_EXPONENT, RustCrypto};

/// How many parsed RSA keys a [`RustCrypto`] keeps by default.
pub const KEPT: usize = 16;

/// The bounds of an RSA key are the key's to say ([`PublicKey::takes`]),
/// so that every implementation of the ports takes the same keys: the
/// floor unless [`RustCrypto::taking_rsa_from`] says otherwise, and the most
/// bits, which is the library's own.
pub use lunarlight_crypto::{FEWEST_RSA_BITS, MOST_RSA_BITS};

/// The RSA keys that were read, and the sizes that are taken.
#[derive(Clone)]
pub(crate) struct Rsa {
    keys: Arc<Mutex<BTreeMap<[u8; 32], Arc<rsa::PrivateKey>>>>,
    most: usize,
    fewest_bits: usize,
}

impl Default for Rsa {
    fn default() -> Self {
        Self {
            keys: Arc::default(),
            most: KEPT,
            fewest_bits: FEWEST_RSA_BITS,
        }
    }
}

/// Shows how many keys are kept, how many may be and the sizes that are
/// taken, and nothing of the keys.
impl fmt::Debug for Rsa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rsa")
            .field("kept", &self.kept())
            .field("most", &self.most)
            .field("fewest_bits", &self.fewest_bits)
            .finish_non_exhaustive()
    }
}

impl Rsa {
    /// The RSA key `key` is, read once and kept. Nothing where the library
    /// refuses it: its numbers do not make a key.
    fn read(&self, key: &PrivateKey) -> Option<Arc<rsa::PrivateKey>> {
        let der = key.pkcs8_der().expose();
        let held: [u8; 32] = <Sha256 as Digest>::digest(der).into();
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
    const fn bits(&self) -> RangeInclusive<usize> {
        self.fewest_bits..=MOST_RSA_BITS
    }

    /// The private key `key` is, where it is one of a size that is taken.
    pub(crate) fn private(&self, key: &PrivateKey) -> Option<Arc<rsa::PrivateKey>> {
        let bits = |key: &Arc<rsa::PrivateKey>| usize::try_from(key.n().bit_width()).ok();
        self.read(key)
            .filter(|key| bits(key).is_some_and(|bits| self.bits().contains(&bits)))
    }

    /// The public key `key` is, where it is an RSA key that is taken: one
    /// the key says is taken from the floor ([`PublicKey::takes_from`]), and
    /// one whose numbers the library makes a key of.
    pub(crate) fn public(&self, key: &PublicKey) -> Option<rsa::PublicKey> {
        let (modulus, exponent) = scheme::rsa_numbers(key)?;
        if !key.takes_from(self.fewest_bits) {
            return None;
        }
        rsa::PublicKey::new_with_size_limits(
            BoxedUint::from_be_slice_vartime(modulus),
            BoxedUint::from_be_slice_vartime(exponent),
            self.bits(),
        )
        .ok()
    }
}

/// Calls the function `$function` with the hash `$hash` names as its type.
macro_rules! with_hash {
    ($hash:expr, $function:ident($($argument:expr),*)) => {
        match $hash {
            Hash::Sha256 => $function::<Sha256>($($argument),*),
            Hash::Sha384 => $function::<Sha384>($($argument),*),
            Hash::Sha512 => $function::<Sha512>($($argument),*),
        }
    };
}

/// The signature of `message` by `key`, over `hash` and padded as `padding`
/// says. The random bytes are the salt of a PSS signature, and the blinding
/// of both: the private key works on a number an observer of its timing
/// does not know. Nothing where there are no random bytes to draw.
pub(crate) fn signed(
    (padding, hash): (Padding, Hash),
    key: &rsa::PrivateKey,
    random: &impl Random,
    message: &[u8],
) -> Option<Vec<u8>> {
    fn over<D>(
        padding: Padding,
        key: &rsa::PrivateKey,
        random: &impl Random,
        message: &[u8],
    ) -> Option<Vec<u8>>
    where
        D: Digest + AssociatedOid + FixedOutputReset,
    {
        let mut drawn = Drawn(random);
        match padding {
            Padding::Pkcs1 => key.pkcs1v15_sign_with_rng::<D, _>(&mut drawn, message),
            Padding::Pss => key.pss_sign_with_rng::<D, _>(&mut drawn, message),
        }
        .ok()
    }
    with_hash!(hash, over(padding, key, random, message))
}

/// Whether `signature` is `key`'s signature of `message`, over `hash` and
/// padded as `padding` says. A PSS signature is held to a salt as long as
/// its hash.
pub(crate) fn holds(
    (padding, hash): (Padding, Hash),
    key: &rsa::PublicKey,
    message: &[u8],
    signature: &[u8],
) -> bool {
    fn over<D>(padding: Padding, key: &rsa::PublicKey, message: &[u8], signature: &[u8]) -> bool
    where
        D: Digest + AssociatedOid + FixedOutputReset,
    {
        match padding {
            Padding::Pkcs1 => key.pkcs1v15_verify::<D>(message, signature),
            Padding::Pss => key.pss_verify::<D>(message, signature),
        }
        .is_ok()
    }
    with_hash!(hash, over(padding, key, message, signature))
}

/// Whether `signature` is the RSASSA-PKCS1-v1_5 signature over SHA-1 of
/// `message` by `key`.
#[cfg(feature = "sha1")]
pub(crate) fn holds_sha1(key: &rsa::PublicKey, message: &[u8], signature: &[u8]) -> bool {
    key.pkcs1v15_verify::<sha1::Sha1>(message, signature)
        .is_ok()
}

/// A private key of `bits` bits drawn from `random`, with the public
/// exponent [`RSA_DRAWN_EXPONENT`], written as PKCS#8. The library draws
/// each prime until it finds one, so how many bytes it takes is its own.
/// The size is the caller's to have asked; the library makes a key of any
/// size it is handed from 1024 bits.
pub(crate) fn drawn<R: Random>(random: &R, bits: usize) -> Result<PrivateKey, DrawError> {
    let mut recorded = Recorded::new(random);
    let made = rsa::PrivateKey::new_with_exp(&mut recorded, bits, RSA_DRAWN_EXPONENT.into())
        .ok()
        .and_then(|key| key.to_pkcs8_der().ok())
        // The document is zeroed when it is dropped, and its one copy is
        // the secret's.
        .and_then(|der| PrivateKey::from_pkcs8(Secret::new(der.as_bytes().to_vec())).ok());
    // Only a draw the host could not make stops the library at a size that
    // is drawn.
    made.ok_or_else(|| {
        recorded
            .failed()
            .map_or(DrawError::UnsupportedBits { bits }, DrawError::Random)
    })
}

/// The public half of the private key `key`.
pub(crate) fn half(key: &rsa::PrivateKey) -> Option<PublicKey> {
    PublicKey::rsa(&key.n().to_be_bytes(), &key.e().to_be_bytes()).ok()
}

impl<R> RustCrypto<R> {
    /// The same implementation, keeping up to `most` parsed RSA keys; none,
    /// so every signature reads its key again, where `most` is zero.
    #[must_use]
    pub const fn keeping(mut self, most: usize) -> Self {
        self.rsa.most = most;
        self
    }

    /// The same implementation, taking RSA keys of `bits` bits and more.
    ///
    /// The floor is the caller's because a rule about key sizes is: one that
    /// has promised to take what another verifier takes sets it there. No
    /// key of fewer than 1024 bits is taken whatever is said here.
    #[must_use]
    pub const fn taking_rsa_from(mut self, bits: usize) -> Self {
        // A floor below the least the crate takes is lifted to that least.
        self.rsa.fewest_bits = match bits.checked_sub(rsa::PublicKey::MIN_SIZE) {
            Some(_) => bits,
            None => rsa::PublicKey::MIN_SIZE,
        };
        self
    }

    /// Whether a signature is checked with `key` at all: no, exactly where
    /// [`RustCrypto::verified`] refuses the key, which is an RSA key outside
    /// the sizes that are taken or whose numbers make no key.
    ///
    /// It is asked before there is a signature to check, by the caller that
    /// tells a key it cannot use from a signature that does not hold.
    #[must_use]
    pub fn takes(&self, key: &PublicKey) -> bool {
        scheme::rsa_numbers(key).is_none() || self.rsa.public(key).is_some()
    }
}

#[cfg(test)]
mod tests;

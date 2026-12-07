//! The ports a signature is made and checked through, and a value sealed
//! and opened, and each of them as a trait object.
//!
//! Each is a plain trait whose methods return `impl Future + Send`, with no
//! `async-trait` and no runtime named (ADR-0002). Signing is a port because
//! the library that signs is the host's to choose: one that builds natively,
//! one that builds for a component, or the host's own Web Crypto. Most
//! answer at once; a host whose library answers with a promise waits on it.

use lunarlight_secret::Secret;

use crate::algorithm::Algorithm;
use crate::error::CryptoError;
use crate::private::{PrivateKey, SharedKey, SigningKey, VerifyingKey};
use crate::public::PublicKey;
use crate::sealed_box::{BoxPrivateKey, BoxPublicKey};

/// The bytes of the nonce a sealed value opens with.
pub const NONCE_LENGTH: usize = 12;

/// The bytes of the tag a sealed value closes with.
pub const TAG_LENGTH: usize = 16;

lunarlight_port::port! {
    /// Makes signatures, with a key it is handed.
    ///
    /// A reference to a signer, a `Box` of one and an `Arc` of one are each a
    /// signer.
    pub trait Signer: Sync {
        /// The signature of `message` by `key` under `algorithm`.
        ///
        /// An ECDSA signature is `r` and `s` at the full length of the curve,
        /// as [`Algorithm`] says.
        ///
        /// # Errors
        ///
        /// [`CryptoError::WrongKey`] where the key is not of the kind the
        /// algorithm takes, [`CryptoError::Refused`] where the implementation
        /// refuses the key, and [`CryptoError::Unsupported`] where it does not
        /// sign under the algorithm.
        fn sign(&self, algorithm: Algorithm, key: SigningKey<'_>, message: &[u8]) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send => sign_boxed;

        /// The public half of `key`: what is published so that others can check
        /// what it signs.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Refused`] where the implementation refuses the key.
        fn public(&self, key: &PrivateKey) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send => public_boxed;
    }

    /// [`Signer`] as a trait object: every `Signer` is one.
    ///
    /// `Signer` returns futures of types each implementation names, so it
    /// cannot be a `dyn Signer`. This is the same port with the futures boxed,
    /// for the caller that chooses an implementation at run time; code generic
    /// over `Signer` never boxes. A `dyn DynSigner` is a [`Signer`] again.
    pub trait DynSigner;
}

lunarlight_port::port! {
    /// Checks signatures, against a key it is handed.
    ///
    /// A reference to a verifier, a `Box` of one and an `Arc` of one are each
    /// a verifier.
    pub trait Verifier: Sync {
        /// Whether `signature` is `key`'s signature of `message` under
        /// `algorithm`.
        ///
        /// A signature that does not hold is `Ok(false)`, and so is one that
        /// cannot be read as a signature at all: to the sender, both are the
        /// same refusal.
        ///
        /// # Errors
        ///
        /// [`CryptoError::WrongKey`] where the key is not of the kind the
        /// algorithm takes, [`CryptoError::Refused`] where the implementation
        /// refuses the key, such as an RSA modulus it holds too short, and
        /// [`CryptoError::Unsupported`] where it does not check the algorithm.
        fn verify(&self, algorithm: Algorithm, key: VerifyingKey<'_>, message: &[u8], signature: &[u8]) -> impl Future<Output = Result<bool, CryptoError>> + Send => verify_boxed;
    }

    /// [`Verifier`] as a trait object: every `Verifier` is one, and a
    /// `dyn DynVerifier` is a [`Verifier`] again.
    pub trait DynVerifier;
}

/// What a value is sealed for: the purpose the key it is sealed under is
/// derived for, and the data it is bound to, both of which must be the same
/// again for it to open.
///
/// A value sealed for one purpose cannot be opened as another's, so one
/// secret can seal values for several without one passing for another.
/// Bound data travels beside the sealed value, and is not in it: the id of
/// the record a token was sealed into, so that a sealed token copied into
/// another record does not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sealing<'a> {
    /// The purpose the key is derived for.
    pub purpose: &'a str,
    /// The data the value is bound to.
    pub bound: &'a [u8],
}

impl<'a> Sealing<'a> {
    /// A value sealed for `purpose`, bound to `bound`.
    #[must_use]
    pub const fn new(purpose: &'a str, bound: &'a [u8]) -> Self {
        Self { purpose, bound }
    }
}

lunarlight_port::port! {
    /// Seals values under a shared key, and opens them again.
    ///
    /// Every implementation writes the same bytes, so a value one seals another
    /// opens: AES-256-GCM, under the 32 bytes HKDF-SHA256 (RFC 5869) derives
    /// from the key's bytes with no salt and the purpose as its info, with the
    /// bound data as the associated data. The sealed value is the
    /// [`NONCE_LENGTH`] bytes of a nonce drawn at random for it, the ciphertext,
    /// and the [`TAG_LENGTH`] bytes of the tag.
    ///
    /// A reference to a sealer, a `Box` of one and an `Arc` of one are each a
    /// sealer.
    pub trait Sealer: Sync {
        /// `plain` sealed under `key` as `sealing` says.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealable`] where nothing can be sealed here.
        fn seal(&self, key: &SharedKey, sealing: Sealing<'_>, plain: &[u8]) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send => seal_boxed;

        /// What `sealed` holds, sealed under `key` as `sealing` says. It is
        /// answered as a secret, because what is sealed is most often a
        /// credential.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealed`] where it was sealed under another key, for
        /// another purpose, bound to other data, or changed since.
        fn open(&self, key: &SharedKey, sealing: Sealing<'_>, sealed: &[u8]) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send => open_boxed;
    }

    /// [`Sealer`] as a trait object: every `Sealer` is one, and a
    /// `dyn DynSealer` is a [`Sealer`] again.
    pub trait DynSealer;
}

lunarlight_port::port! {
    /// Seals values in a sealed box, as libsodium's `crypto_box_seal`
    /// defines it, and opens them again.
    ///
    /// A sealed box is for a recipient alone, from a sender who keeps nothing
    /// that opens it: each value is sealed under a key pair made for it
    /// alone, whose private half is forgotten at once. The box is that pair's
    /// public half, then libsodium's `crypto_box_easy` of the value, which is
    /// a tag and the ciphertext. The nonce is the 24 bytes of BLAKE2b of the
    /// two public halves, the box's first; the key is HSalsa20 of the X25519
    /// secret they share; the cipher is XSalsa20 and the tag Poly1305, so a
    /// box is [`BOX_SEAL_BYTES`](crate::BOX_SEAL_BYTES) longer than its
    /// value. Every implementation writes those bytes, so libsodium opens
    /// what any of them seals, and each opens what libsodium seals.
    ///
    /// Unlike [`Sealer`], a box is bound to no purpose and no other data,
    /// and proves nothing of who sealed it.
    ///
    /// A reference to one, a `Box` of one and an `Arc` of one are each one.
    pub trait BoxSealer: Sync {
        /// `plain` sealed in a box only `to`'s private half opens.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealable`] where nothing can be sealed here: the
        /// host has no random bytes for the key pair. [`CryptoError::Refused`]
        /// where `to` is a point of small order, whose secret with any key is
        /// known to all, which libsodium refuses too.
        fn seal_box(&self, to: &BoxPublicKey, plain: &[u8]) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send => seal_box_boxed;

        /// What `sealed` holds, sealed under `key`'s public half. It is
        /// answered as a secret, because what is sealed is most often a
        /// credential.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Unsealed`] where it was sealed under another key,
        /// is shorter than a box, or was changed since.
        fn open_box(&self, key: &BoxPrivateKey, sealed: &[u8]) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send => open_box_boxed;

        /// The public half of `key`: what is published so that others can
        /// seal values for it.
        ///
        /// # Errors
        ///
        /// [`CryptoError::Refused`] where the implementation refuses the key.
        fn box_public(&self, key: &BoxPrivateKey) -> impl Future<Output = Result<BoxPublicKey, CryptoError>> + Send => box_public_boxed;
    }

    /// [`BoxSealer`] as a trait object: every `BoxSealer` is one, and a
    /// `dyn DynBoxSealer` is a [`BoxSealer`] again.
    pub trait DynBoxSealer;
}

#[cfg(test)]
mod tests;

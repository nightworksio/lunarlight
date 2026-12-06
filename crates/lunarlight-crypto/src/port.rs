//! The ports a signature is made and checked through, and a value sealed
//! and opened, and each of them as a trait object.
//!
//! Each is a plain trait whose methods return `impl Future + Send`, with no
//! `async-trait` and no runtime named (ADR-0002). Signing is a port because
//! the library that signs is the host's to choose: one that builds natively,
//! one that builds for a component, or the host's own Web Crypto. Most
//! answer at once; a host whose library answers with a promise waits on it.

use std::future::Future;
use std::sync::Arc;

use lunarlight_secret::{Boxed, Secret};

use crate::algorithm::Algorithm;
use crate::error::CryptoError;
use crate::private::{PrivateKey, SharedKey, SigningKey, VerifyingKey};
use crate::public::PublicKey;

/// The bytes of the nonce a sealed value opens with.
pub const NONCE_LENGTH: usize = 12;

/// The bytes of the tag a sealed value closes with.
pub const TAG_LENGTH: usize = 16;

/// Makes signatures, with a key it is handed.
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
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send;

    /// The public half of `key`: what is published so that others can check
    /// what it signs.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Refused`] where the implementation refuses the key.
    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send;
}

/// Checks signatures, against a key it is handed.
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
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send;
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

/// Seals values under a shared key, and opens them again.
///
/// Every implementation writes the same bytes, so a value one seals another
/// opens: AES-256-GCM, under the 32 bytes HKDF-SHA256 (RFC 5869) derives
/// from the key's bytes with no salt and the purpose as its info, with the
/// bound data as the associated data. The sealed value is the
/// [`NONCE_LENGTH`] bytes of a nonce drawn at random for it, the ciphertext,
/// and the [`TAG_LENGTH`] bytes of the tag.
pub trait Sealer: Sync {
    /// `plain` sealed under `key` as `sealing` says.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Unsealable`] where nothing can be sealed here.
    fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send;

    /// What `sealed` holds, sealed under `key` as `sealing` says. It is
    /// answered as a secret, because what is sealed is most often a
    /// credential.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Unsealed`] where it was sealed under another key, for
    /// another purpose, bound to other data, or changed since.
    fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send;
}

/// [`Signer`] as a trait object: every `Signer` is one.
///
/// `Signer` returns futures of types each implementation names, so it
/// cannot be a `dyn Signer`. This is the same port with the futures boxed,
/// for the caller that chooses an implementation at run time; code generic
/// over `Signer` never boxes.
pub trait DynSigner: Sync {
    /// The signature of `message` by `key` under `algorithm`.
    fn sign_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: SigningKey<'a>,
        message: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;

    /// The public half of `key`.
    fn public_boxed<'a>(&'a self, key: &'a PrivateKey)
    -> Boxed<'a, Result<PublicKey, CryptoError>>;
}

impl<T: Signer> DynSigner for T {
    fn sign_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: SigningKey<'a>,
        message: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>> {
        Box::pin(self.sign(algorithm, key, message))
    }

    fn public_boxed<'a>(
        &'a self,
        key: &'a PrivateKey,
    ) -> Boxed<'a, Result<PublicKey, CryptoError>> {
        Box::pin(self.public(key))
    }
}

/// [`Verifier`] as a trait object: every `Verifier` is one.
pub trait DynVerifier: Sync {
    /// Whether `signature` is `key`'s signature of `message` under
    /// `algorithm`.
    fn verify_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: VerifyingKey<'a>,
        message: &'a [u8],
        signature: &'a [u8],
    ) -> Boxed<'a, Result<bool, CryptoError>>;
}

impl<T: Verifier> DynVerifier for T {
    fn verify_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: VerifyingKey<'a>,
        message: &'a [u8],
        signature: &'a [u8],
    ) -> Boxed<'a, Result<bool, CryptoError>> {
        Box::pin(self.verify(algorithm, key, message, signature))
    }
}

/// [`Sealer`] as a trait object: every `Sealer` is one.
pub trait DynSealer: Sync {
    /// `plain` sealed under `key` as `sealing` says.
    fn seal_boxed<'a>(
        &'a self,
        key: &'a SharedKey,
        sealing: Sealing<'a>,
        plain: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;

    /// What `sealed` holds, sealed under `key` as `sealing` says.
    fn open_boxed<'a>(
        &'a self,
        key: &'a SharedKey,
        sealing: Sealing<'a>,
        sealed: &'a [u8],
    ) -> Boxed<'a, Result<Secret<Vec<u8>>, CryptoError>>;
}

impl<T: Sealer> DynSealer for T {
    fn seal_boxed<'a>(
        &'a self,
        key: &'a SharedKey,
        sealing: Sealing<'a>,
        plain: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>> {
        Box::pin(self.seal(key, sealing, plain))
    }

    fn open_boxed<'a>(
        &'a self,
        key: &'a SharedKey,
        sealing: Sealing<'a>,
        sealed: &'a [u8],
    ) -> Boxed<'a, Result<Secret<Vec<u8>>, CryptoError>> {
        Box::pin(self.open(key, sealing, sealed))
    }
}

/// Implements a port for its trait object, alone and with `Send`, and for
/// a reference, a `Box` and an `Arc` of any implementation, so code generic
/// over the port takes a `&dyn Dyn…` or a `Box<dyn Dyn…>` as readily as an
/// implementation it owns. An `Arc` asks `Send` of what it shares, because
/// it is `Sync`, as a port must be, only where its content is both.
macro_rules! forwarded {
    ($port:ident, $object:ident, $(fn $method:ident / $boxed:ident ($($argument:ident: $kind:ty),*) -> $answer:ty;)*) => {
        impl $port for dyn $object + '_ {
            $(fn $method(&self, $($argument: $kind),*) -> impl Future<Output = $answer> + Send {
                // The arguments borrow for lifetimes of their own, and the
                // boxed future for the shortest of them; an `async` block
                // names a type that holds each.
                async move { self.$boxed($($argument),*).await }
            })*
        }

        impl $port for dyn $object + Send + '_ {
            $(fn $method(&self, $($argument: $kind),*) -> impl Future<Output = $answer> + Send {
                // The arguments borrow for lifetimes of their own, and the
                // boxed future for the shortest of them; an `async` block
                // names a type that holds each.
                async move { self.$boxed($($argument),*).await }
            })*
        }

        impl<T: $port + ?Sized> $port for &T {
            $(fn $method(&self, $($argument: $kind),*) -> impl Future<Output = $answer> + Send {
                (**self).$method($($argument),*)
            })*
        }

        impl<T: $port + ?Sized> $port for Box<T> {
            $(fn $method(&self, $($argument: $kind),*) -> impl Future<Output = $answer> + Send {
                (**self).$method($($argument),*)
            })*
        }

        impl<T: $port + Send + ?Sized> $port for Arc<T> {
            $(fn $method(&self, $($argument: $kind),*) -> impl Future<Output = $answer> + Send {
                (**self).$method($($argument),*)
            })*
        }
    };
}

forwarded!(
    Signer, DynSigner,
    fn sign / sign_boxed (algorithm: Algorithm, key: SigningKey<'_>, message: &[u8]) -> Result<Vec<u8>, CryptoError>;
    fn public / public_boxed (key: &PrivateKey) -> Result<PublicKey, CryptoError>;
);

forwarded!(
    Verifier, DynVerifier,
    fn verify / verify_boxed (algorithm: Algorithm, key: VerifyingKey<'_>, message: &[u8], signature: &[u8]) -> Result<bool, CryptoError>;
);

forwarded!(
    Sealer, DynSealer,
    fn seal / seal_boxed (key: &SharedKey, sealing: Sealing<'_>, plain: &[u8]) -> Result<Vec<u8>, CryptoError>;
    fn open / open_boxed (key: &SharedKey, sealing: Sealing<'_>, sealed: &[u8]) -> Result<Secret<Vec<u8>>, CryptoError>;
);

#[cfg(test)]
mod tests;

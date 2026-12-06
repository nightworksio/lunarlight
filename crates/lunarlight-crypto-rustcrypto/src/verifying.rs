//! Signatures checked in pure Rust.

use std::future::{Future, ready};

use hmac::{Hmac, KeyInit as _, Mac as _};
use lunarlight_crypto::{Algorithm, CryptoError, Verifier, VerifyingKey};

use crate::RustCrypto;
#[cfg(feature = "asymmetric")]
use crate::scheme::Scheme;
use crate::scheme::{self, Hash};

/// Whether `signature` is the HMAC of `message` under `key` over `hash`,
/// compared in time that says nothing of where the two differ.
fn mac_holds(hash: Hash, key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    /// The comparison over the hash `$hash`.
    macro_rules! over {
        ($hash:ty) => {
            Hmac::<$hash>::new_from_slice(key)
                .is_ok_and(|mac| mac.chain_update(message).verify_slice(signature).is_ok())
        };
    }
    match hash {
        Hash::Sha256 => over!(sha2::Sha256),
        Hash::Sha384 => over!(sha2::Sha384),
        Hash::Sha512 => over!(sha2::Sha512),
    }
}

impl<R> RustCrypto<R> {
    /// Whether `signature` is `key`'s signature of `message` under
    /// `algorithm`, as [`Verifier::verify`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Verifier::verify`].
    pub fn verified(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        let unsupported = CryptoError::Unsupported { algorithm };
        match key.fitting(algorithm)? {
            VerifyingKey::Shared(shared) => {
                let hash = scheme::hmac(algorithm).ok_or(unsupported)?;
                let key = shared.secret().expose();
                Ok(mac_holds(hash, key, message, signature))
            }
            // A point that is not on its curve, and an Ed25519 key a strict
            // check does not take, signed nothing; an RSA key the library
            // does not take is refused.
            #[cfg(feature = "asymmetric")]
            VerifyingKey::Public(public) => match scheme::scheme(algorithm).ok_or(unsupported)? {
                #[cfg(feature = "rsa")]
                Scheme::Rsa(padding, hash) => {
                    let key = self
                        .rsa
                        .public(public)
                        .ok_or(CryptoError::Refused { name: None })?;
                    Ok(crate::keys::holds(
                        (padding, hash),
                        &key,
                        message,
                        signature,
                    ))
                }
                #[cfg(feature = "ecdsa")]
                Scheme::EcdsaP256 => Ok(scheme::point(public)
                    .is_some_and(|point| crate::ecdsa::p256::holds(point, message, signature))),
                #[cfg(feature = "ecdsa")]
                Scheme::EcdsaP384 => Ok(scheme::point(public)
                    .is_some_and(|point| crate::ecdsa::p384::holds(point, message, signature))),
                #[cfg(feature = "ed25519")]
                Scheme::Ed25519 => Ok(scheme::ed25519(public)
                    .is_some_and(|key| crate::ed25519::holds(key, message, signature))),
            },
            #[cfg(not(feature = "asymmetric"))]
            VerifyingKey::Public(_) => Err(unsupported),
        }
    }
}

impl<R: Sync> Verifier for RustCrypto<R> {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(self.verified(algorithm, key, message, signature))
    }
}

#[cfg(test)]
mod tests;

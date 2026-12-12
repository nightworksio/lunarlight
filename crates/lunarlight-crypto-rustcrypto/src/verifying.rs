//! Signatures checked in pure Rust.

use std::future::{Future, ready};

use hmac::{Hmac, KeyInit as _, Mac as _};
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
use lunarlight_crypto::PublicKey;
use lunarlight_crypto::{Algorithm, CryptoError, Verifier, VerifyingKey};

use crate::RustCrypto;
#[cfg(any(feature = "ml-dsa", feature = "sha1"))]
use crate::scheme::Check;
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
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
            VerifyingKey::Public(public) => {
                #[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
                if let Some(scheme) = scheme::scheme(algorithm) {
                    return self.made(scheme, public, message, signature);
                }
                // An algorithm that is checked and never made, or else one
                // of a family this build leaves out. With every family in
                // the build, every algorithm of a public key is one or the
                // other of those it carries out.
                #[cfg(any(feature = "ml-dsa", feature = "sha1"))]
                let checked = scheme::check(algorithm).map(|check| match check {
                    #[cfg(feature = "sha1")]
                    Check::RsaSha1 => Ok(crate::keys::holds_sha1(
                        &self.rsa_key(public)?,
                        message,
                        signature,
                    )),
                    #[cfg(feature = "ml-dsa")]
                    Check::MlDsa => Ok(scheme::ml_dsa(public).is_some_and(|(kind, key)| {
                        crate::ml_dsa::holds(kind, key, message, signature)
                    })),
                });
                #[cfg(not(any(feature = "ml-dsa", feature = "sha1")))]
                let checked = {
                    let _ = (public, message, signature);
                    None
                };
                checked.unwrap_or(Err(unsupported))
            }
        }
    }

    /// Whether `signature` is `key`'s of `message` as `scheme` makes one.
    ///
    /// A point that is not on its curve, and an Ed25519 key a strict check
    /// does not take, signed nothing; an RSA key the library does not take
    /// is refused.
    #[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
    fn made(
        &self,
        scheme: Scheme,
        key: &PublicKey,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        match scheme {
            #[cfg(feature = "rsa")]
            Scheme::Rsa(padding, hash) => {
                let key = self.rsa_key(key)?;
                Ok(crate::keys::holds(
                    (padding, hash),
                    &key,
                    message,
                    signature,
                ))
            }
            #[cfg(feature = "ecdsa")]
            Scheme::EcdsaP256(hash) => Ok(scheme::point(key)
                .is_some_and(|point| crate::ecdsa::p256::holds(point, hash, message, signature))),
            #[cfg(feature = "ecdsa")]
            Scheme::EcdsaP384(hash) => Ok(scheme::point(key)
                .is_some_and(|point| crate::ecdsa::p384::holds(point, hash, message, signature))),
            #[cfg(feature = "ed25519")]
            Scheme::Ed25519 => Ok(scheme::ed25519(key)
                .is_some_and(|key| crate::ed25519::holds(key, message, signature))),
        }
    }

    /// The RSA key `key` is, where the library takes it, and its refusal
    /// where it does not.
    #[cfg(feature = "rsa")]
    fn rsa_key(&self, key: &PublicKey) -> Result<rsa::PublicKey, CryptoError> {
        self.rsa
            .public(key)
            .ok_or(CryptoError::Refused { name: None })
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

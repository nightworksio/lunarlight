//! Signatures checked in pure Rust.

use std::future::{Future, ready};

use lunarlight_crypto::{Algorithm, CryptoError, PublicKey, Verifier, VerifyingKey};

use crate::RustCrypto;
use crate::scheme;
#[cfg(any(feature = "ml-dsa", feature = "sha1"))]
use crate::scheme::Check;
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
use crate::scheme::Scheme;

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
                // Compared in time that says nothing of where the two
                // differ, by the crypto crate, which computes the HMAC.
                Ok(lunarlight_crypto::hmac_holds(
                    shared, hash, message, signature,
                ))
            }
            VerifyingKey::Public(public) => {
                // An algorithm this build makes signatures with. A point
                // that is not on its curve, and an Ed25519 key a strict
                // check does not take, signed nothing; an RSA key the
                // library does not take is refused.
                #[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
                if let Some(scheme) = scheme::scheme(algorithm) {
                    return Ok(match scheme {
                        #[cfg(feature = "rsa")]
                        Scheme::Rsa(padding, hash) => crate::keys::holds(
                            (padding, hash),
                            &self.rsa_key(public)?,
                            message,
                            signature,
                        ),
                        #[cfg(feature = "ecdsa")]
                        Scheme::EcdsaP256(hash) => scheme::point(public).is_some_and(|point| {
                            crate::ecdsa::p256::holds(point, hash, message, signature)
                        }),
                        #[cfg(feature = "ecdsa")]
                        Scheme::EcdsaP384(hash) => scheme::point(public).is_some_and(|point| {
                            crate::ecdsa::p384::holds(point, hash, message, signature)
                        }),
                        #[cfg(feature = "ed25519")]
                        Scheme::Ed25519 => scheme::ed25519(public)
                            .is_some_and(|key| crate::ed25519::holds(key, message, signature)),
                    });
                }
                // An algorithm that is checked and never made, or else one
                // of a family this build leaves out. With every family in
                // the build, every algorithm of a public key is one or the
                // other of those it carries out.
                self.verified_unmade(algorithm, public, message, signature)
            }
        }
    }

    /// Whether `signature` is `key`'s signature of `message` under
    /// `algorithm`, where the algorithm is one that is checked and never
    /// made, ML-DSA or RSA over SHA-1, as [`RustCrypto::verified`] answers
    /// it. An implementation that makes and checks the other algorithms
    /// with a library of its own hands these on to it.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Unsupported`] for an algorithm that is made, or one
    /// of a family this build leaves out, and as [`Verifier::verify`]: a
    /// key of another kind than the algorithm's, and an RSA key a
    /// [`PublicKey`] does not take, is refused.
    pub fn verified_unmade(
        &self,
        algorithm: Algorithm,
        key: &PublicKey,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        VerifyingKey::Public(key).fitting(algorithm)?;
        #[cfg(any(feature = "ml-dsa", feature = "sha1"))]
        let checked = scheme::check(algorithm).map(|check| match check {
            #[cfg(feature = "sha1")]
            Check::RsaSha1 => Ok(crate::keys::holds_sha1(
                &self.rsa_key(key)?,
                message,
                signature,
            )),
            #[cfg(feature = "ml-dsa")]
            Check::MlDsa => Ok(scheme::ml_dsa(key)
                .is_some_and(|(kind, key)| crate::ml_dsa::holds(kind, key, message, signature))),
        });
        #[cfg(not(any(feature = "ml-dsa", feature = "sha1")))]
        let checked = {
            let _ = (key, message, signature);
            None
        };
        checked.unwrap_or(Err(CryptoError::Unsupported { algorithm }))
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

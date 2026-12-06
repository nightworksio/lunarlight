//! Signatures checked in pure Rust.

use std::future::{Future, ready};

use hmac::{Hmac, KeyInit as _, Mac as _};
use lunarlight_crypto::{Algorithm, CryptoError, Verifier, VerifyingKey};
use rsa::BoxedUint;
use sha2::digest::{Digest, FixedOutputReset, const_oid::AssociatedOid};

use crate::ecdsa::{p256, p384};
use crate::scheme::{self, Hash, Padding, Scheme, with_hash};
use crate::{RustCrypto, ed25519};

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

/// Whether `signature` is `key`'s RSA signature of `message`, hashed with
/// `D` and padded as `padding` says. A PSS signature is held to a salt as
/// long as its hash.
fn rsa_holds<D>(padding: Padding, key: &rsa::PublicKey, message: &[u8], signature: &[u8]) -> bool
where
    D: Digest + AssociatedOid + FixedOutputReset,
{
    match padding {
        Padding::Pkcs1 => key.pkcs1v15_verify::<D>(message, signature),
        Padding::Pss => key.pss_verify::<D>(message, signature),
    }
    .is_ok()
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
        let public = match key.fitting(algorithm)? {
            VerifyingKey::Shared(shared) => {
                let hash = scheme::hmac(algorithm).ok_or(unsupported)?;
                let key = shared.secret().expose();
                return Ok(mac_holds(hash, key, message, signature));
            }
            VerifyingKey::Public(public) => public,
        };
        match scheme::scheme(algorithm).ok_or(unsupported)? {
            Scheme::Rsa(padding, hash) => {
                // The library holds the key to the sizes that are taken, and
                // to an odd modulus and an exponent within its bounds.
                let key = scheme::rsa_numbers(public)
                    .and_then(|(modulus, exponent)| {
                        rsa::PublicKey::new_with_size_limits(
                            BoxedUint::from_be_slice_vartime(modulus),
                            BoxedUint::from_be_slice_vartime(exponent),
                            self.rsa_bits(),
                        )
                        .ok()
                    })
                    .ok_or(CryptoError::Refused { name: None })?;
                Ok(with_hash!(
                    hash,
                    rsa_holds(padding, &key, message, signature)
                ))
            }
            Scheme::EcdsaP256 => {
                Ok(scheme::point(public)
                    .is_some_and(|point| p256::holds(point, message, signature)))
            }
            Scheme::EcdsaP384 => {
                Ok(scheme::point(public)
                    .is_some_and(|point| p384::holds(point, message, signature)))
            }
            Scheme::Ed25519 => {
                Ok(scheme::ed25519(public)
                    .is_some_and(|key| ed25519::holds(key, message, signature)))
            }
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

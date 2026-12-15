//! Signatures made in pure Rust, and the public half of a private key.

use std::future::{Future, ready};

use hmac::{Hmac, KeyInit as _, Mac as _};
use lunarlight_crypto::{Algorithm, CryptoError, PrivateKey, PublicKey, Signer, SigningKey};
use lunarlight_rand::Random;

use crate::RustCrypto;
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
use crate::scheme::Scheme;
use crate::scheme::{self, Hash};

/// The HMAC of `message` under `key`, over `hash`.
pub(crate) fn mac(hash: Hash, key: &[u8], message: &[u8]) -> Option<Vec<u8>> {
    /// The HMAC over the hash `$hash`. A key of any length is one.
    macro_rules! over {
        ($hash:ty) => {
            Hmac::<$hash>::new_from_slice(key)
                .ok()
                .map(|mac| mac.chain_update(message).finalize().into_bytes().to_vec())
        };
    }
    match hash {
        Hash::Sha256 => over!(sha2::Sha256),
        Hash::Sha384 => over!(sha2::Sha384),
        Hash::Sha512 => over!(sha2::Sha512),
    }
}

/// The Ed25519 key the PKCS#8 `der` holds, made from its seed as the
/// crypto crate reads it, so that every way a key is written reads here as
/// it does in every implementation. Nothing where it carries a public key
/// that is not its own: it would sign what nobody checks.
#[cfg(feature = "ed25519")]
fn ed25519(der: &[u8]) -> Option<ed25519_dalek::SigningKey> {
    let read = lunarlight_crypto::Ed25519Pkcs8::read(der).ok()?;
    let key = ed25519_dalek::SigningKey::from_bytes(read.seed());
    let own = read
        .public()
        .is_none_or(|public| key.verifying_key().as_bytes() == public);
    own.then_some(key)
}

impl<R: Random> RustCrypto<R> {
    /// The signature of `message` by `key` under `algorithm`, as
    /// [`Signer::sign`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Signer::sign`].
    pub fn signed(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let unsupported = CryptoError::Unsupported { algorithm };
        match key.fitting(algorithm)? {
            SigningKey::Shared(shared) => {
                let hash = scheme::hmac(algorithm).ok_or(unsupported)?;
                mac(hash, shared.secret().expose(), message)
            }
            #[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
            SigningKey::Private(private) => {
                #[cfg(any(feature = "ecdsa", feature = "ed25519"))]
                let der = private.pkcs8_der().expose();
                // Nothing where the library refuses the key, or there are
                // no random bytes for a signature that needs them.
                match scheme::scheme(algorithm).ok_or(unsupported)? {
                    #[cfg(feature = "rsa")]
                    Scheme::Rsa(padding, hash) => self.rsa.private(private).and_then(|key| {
                        crate::keys::signed((padding, hash), &key, &self.random, message)
                    }),
                    #[cfg(feature = "ecdsa")]
                    Scheme::EcdsaP256(hash) => crate::ecdsa::p256::signed(der, hash, message),
                    #[cfg(feature = "ecdsa")]
                    Scheme::EcdsaP384(hash) => crate::ecdsa::p384::signed(der, hash, message),
                    #[cfg(feature = "ed25519")]
                    Scheme::Ed25519 => ed25519(der).map(|key| {
                        use ed25519_dalek::Signer as _;
                        key.sign(message).to_bytes().to_vec()
                    }),
                }
            }
            #[cfg(not(any(feature = "ecdsa", feature = "ed25519", feature = "rsa")))]
            SigningKey::Private(_) => return Err(unsupported),
        }
        .ok_or_else(|| refused(key))
    }

    /// The public half of `key`, as [`Signer::public`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Signer::public`], and [`CryptoError::UnsupportedKey`] for a key
    /// of a kind whose family of algorithms the build was made without.
    pub fn public_half(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        #[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
        if let Some(scheme) = scheme::reading(key.kind()) {
            #[cfg(feature = "ecdsa")]
            use lunarlight_crypto::Curve;
            // The public half, worked out under `scheme`, a scheme of the
            // key's kind, or nothing where the library refuses the key.
            let half = || -> Option<PublicKey> {
                #[cfg(any(feature = "ecdsa", feature = "ed25519"))]
                let der = key.pkcs8_der().expose();
                match scheme {
                    #[cfg(feature = "rsa")]
                    Scheme::Rsa(..) => crate::keys::half(&*self.rsa.private(key)?),
                    #[cfg(feature = "ecdsa")]
                    Scheme::EcdsaP256(_) => {
                        PublicKey::ec(Curve::P256, &crate::ecdsa::p256::half(der)?).ok()
                    }
                    #[cfg(feature = "ecdsa")]
                    Scheme::EcdsaP384(_) => {
                        PublicKey::ec(Curve::P384, &crate::ecdsa::p384::half(der)?).ok()
                    }
                    #[cfg(feature = "ed25519")]
                    Scheme::Ed25519 => {
                        PublicKey::ed25519(ed25519(der)?.verifying_key().as_bytes()).ok()
                    }
                }
            };
            return half().ok_or_else(|| refused(SigningKey::Private(key)));
        }
        // Nothing here reads a key of the kind: that is no refusal of the
        // key, which another build or implementation would take.
        Err(CryptoError::UnsupportedKey {
            kind: key.kind(),
            name: key.name().map(str::to_owned),
        })
    }
}

/// The refusal of `key`, by the name of the secret it was read from.
fn refused(key: SigningKey<'_>) -> CryptoError {
    CryptoError::Refused {
        name: key.name().map(str::to_owned),
    }
}

impl<R: Random> Signer for RustCrypto<R> {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(self.signed(algorithm, key, message))
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(self.public_half(key))
    }
}

#[cfg(test)]
mod tests;

//! Signatures made in pure Rust, and the public half of a private key.

use std::future::{Future, ready};
use std::sync::Arc;

use ed25519_dalek::Signer as _;
use ed25519_dalek::pkcs8::DecodePrivateKey as _;
use hmac::{Hmac, KeyInit as _, Mac as _};
use lunarlight_crypto::{Algorithm, CryptoError, PrivateKey, PublicKey, Signer, SigningKey};
use lunarlight_rand::Random;
use rsa::traits::PublicKeyParts as _;
use sha2::digest::{Digest, FixedOutputReset, const_oid::AssociatedOid};

use crate::RustCrypto;
use crate::ecdsa::{p256, p384};
use crate::random::Drawn;
use crate::scheme::{self, Hash, Padding, Scheme, with_hash};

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

/// The RSA signature of `message` by `key`, hashed with `D` and padded as
/// `padding` says. The random bytes are the salt of a PSS signature, and
/// the blinding of both: the private key works on a number an observer of
/// its timing does not know.
fn rsa_signed<D>(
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

/// The Ed25519 key the PKCS#8 `der` holds. Nothing where it carries a public
/// key that is not its own.
fn ed25519(der: &[u8]) -> Option<ed25519_dalek::SigningKey> {
    ed25519_dalek::SigningKey::from_pkcs8_der(der).ok()
}

impl<R> RustCrypto<R> {
    /// The RSA key `key` is, where it is one of a size that is taken.
    fn rsa_taken(&self, key: &PrivateKey) -> Option<Arc<rsa::PrivateKey>> {
        let bits = |key: &Arc<rsa::PrivateKey>| usize::try_from(key.n().bit_width()).ok();
        self.rsa_key(key)
            .filter(|key| bits(key).is_some_and(|bits| self.rsa_bits().contains(&bits)))
    }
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
        let private = match key.fitting(algorithm)? {
            SigningKey::Shared(shared) => {
                let hash = scheme::hmac(algorithm).ok_or(unsupported)?;
                return mac(hash, shared.secret().expose(), message).ok_or_else(|| refused(key));
            }
            SigningKey::Private(private) => private,
        };
        let der = private.pkcs8_der().expose();
        match scheme::scheme(algorithm).ok_or(unsupported)? {
            Scheme::Rsa(padding, hash) => self
                .rsa_taken(private)
                .and_then(|key| with_hash!(hash, rsa_signed(padding, &key, &self.random, message))),
            Scheme::EcdsaP256 => p256::signed(der, message),
            Scheme::EcdsaP384 => p384::signed(der, message),
            Scheme::Ed25519 => ed25519(der).map(|key| key.sign(message).to_bytes().to_vec()),
        }
        .ok_or_else(|| refused(key))
    }

    /// The public half of `key`, as [`Signer::public`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Signer::public`].
    pub fn public_half(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        let der = key.pkcs8_der().expose();
        let half = |scheme| match scheme {
            Scheme::Rsa(..) => {
                let key = self.rsa_taken(key)?;
                PublicKey::rsa(&key.n().to_be_bytes(), &key.e().to_be_bytes()).ok()
            }
            Scheme::EcdsaP256 => {
                PublicKey::ec(lunarlight_crypto::Curve::P256, &p256::half(der)?).ok()
            }
            Scheme::EcdsaP384 => {
                PublicKey::ec(lunarlight_crypto::Curve::P384, &p384::half(der)?).ok()
            }
            Scheme::Ed25519 => PublicKey::ed25519(ed25519(der)?.verifying_key().as_bytes()).ok(),
        };
        scheme::reading(key.kind())
            .and_then(half)
            .ok_or_else(|| refused(SigningKey::Private(key)))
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

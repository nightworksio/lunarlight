//! Signatures made with ring, and the public half of a private key.

use std::future::{Future, ready};

use lunarlight_crypto::{
    Algorithm, CryptoError, Curve, KeyKind, PrivateKey, PublicKey, Signer, SigningKey,
};
use ring::hmac;
use ring::signature::{
    ECDSA_P256_SHA256_FIXED_SIGNING, ECDSA_P384_SHA384_FIXED_SIGNING, EcdsaKeyPair,
    EcdsaSigningAlgorithm, Ed25519KeyPair, KeyPair as _, RSA_PKCS1_SHA256, RSA_PKCS1_SHA384,
    RSA_PKCS1_SHA512, RSA_PSS_SHA256, RSA_PSS_SHA384, RSA_PSS_SHA512, RsaEncoding,
};

use crate::Ring;

/// The HMAC of `algorithm`, where it is one.
pub(crate) const fn hmac(algorithm: Algorithm) -> Option<hmac::Algorithm> {
    match algorithm {
        Algorithm::HmacSha256 => Some(hmac::HMAC_SHA256),
        Algorithm::HmacSha384 => Some(hmac::HMAC_SHA384),
        Algorithm::HmacSha512 => Some(hmac::HMAC_SHA512),
        _ => None,
    }
}

/// The RSA padding and hash of `algorithm`, where it is one.
fn rsa(algorithm: Algorithm) -> Option<&'static dyn RsaEncoding> {
    match algorithm {
        Algorithm::RsaPkcs1Sha256 => Some(&RSA_PKCS1_SHA256),
        Algorithm::RsaPkcs1Sha384 => Some(&RSA_PKCS1_SHA384),
        Algorithm::RsaPkcs1Sha512 => Some(&RSA_PKCS1_SHA512),
        Algorithm::RsaPssSha256 => Some(&RSA_PSS_SHA256),
        Algorithm::RsaPssSha384 => Some(&RSA_PSS_SHA384),
        Algorithm::RsaPssSha512 => Some(&RSA_PSS_SHA512),
        _ => None,
    }
}

/// The ECDSA signing of the curve `curve`, its signature `r` and `s` at the
/// curve's full length.
const fn ecdsa(curve: Curve) -> Option<&'static EcdsaSigningAlgorithm> {
    match curve {
        Curve::P256 => Some(&ECDSA_P256_SHA256_FIXED_SIGNING),
        Curve::P384 => Some(&ECDSA_P384_SHA384_FIXED_SIGNING),
        _ => None,
    }
}

impl Ring {
    /// The signature of `message` by `key` under `algorithm`, which the key
    /// is known to fit.
    fn signed(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let refused = || CryptoError::Refused {
            name: key.name().map(str::to_owned),
        };
        match (key, algorithm.key()) {
            (SigningKey::Shared(shared), _) => {
                let hmac = hmac(algorithm).ok_or(CryptoError::Unsupported { algorithm })?;
                let key = hmac::Key::new(hmac, shared.secret().expose());
                Ok(hmac::sign(&key, message).as_ref().to_vec())
            }
            (SigningKey::Private(private), KeyKind::Rsa) => {
                let padding = rsa(algorithm).ok_or(CryptoError::Unsupported { algorithm })?;
                let pair = self.rsa_pair(private).ok_or_else(refused)?;
                let mut signature = vec![0; pair.public().modulus_len()];
                pair.sign(padding, &self.random, message, &mut signature)
                    .map_err(|_| refused())?;
                Ok(signature)
            }
            (SigningKey::Private(private), KeyKind::Ec(curve)) => {
                let signing = ecdsa(curve).ok_or(CryptoError::Unsupported { algorithm })?;
                let pair =
                    EcdsaKeyPair::from_pkcs8(signing, private.pkcs8_der().expose(), &self.random)
                        .map_err(|_| refused())?;
                let signature = pair.sign(&self.random, message).map_err(|_| refused())?;
                Ok(signature.as_ref().to_vec())
            }
            (SigningKey::Private(private), KeyKind::Ed25519) => {
                let pair = ed25519(private).ok_or_else(refused)?;
                Ok(pair.sign(message).as_ref().to_vec())
            }
            (SigningKey::Private(_), _) => Err(CryptoError::Unsupported { algorithm }),
        }
    }

    /// The public half of `key`.
    fn half(&self, key: &PrivateKey) -> Option<PublicKey> {
        match key.kind() {
            KeyKind::Rsa => PublicKey::from_pkcs1(self.rsa_pair(key)?.public().as_ref()).ok(),
            KeyKind::Ec(curve) => {
                let pair =
                    EcdsaKeyPair::from_pkcs8(ecdsa(curve)?, key.pkcs8_der().expose(), &self.random)
                        .ok()?;
                PublicKey::ec(curve, pair.public_key().as_ref()).ok()
            }
            KeyKind::Ed25519 => PublicKey::ed25519(ed25519(key)?.public_key().as_ref()).ok(),
            _ => None,
        }
    }
}

/// The Ed25519 pair `key` is.
fn ed25519(key: &PrivateKey) -> Option<Ed25519KeyPair> {
    Ed25519KeyPair::from_pkcs8_maybe_unchecked(key.pkcs8_der().expose()).ok()
}

impl Signer for Ring {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(
            key.fitting(algorithm)
                .and_then(|key| self.signed(algorithm, key, message)),
        )
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(self.half(key).ok_or_else(|| CryptoError::Refused {
            name: key.name().map(str::to_owned),
        }))
    }
}

#[cfg(test)]
mod tests;

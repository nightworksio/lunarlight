//! Signatures checked with ring.

use std::future::{Future, ready};

use lunarlight_crypto::{Algorithm, CryptoError, Material, Verifier, VerifyingKey};
use ring::hmac;
use ring::signature::{
    ECDSA_P256_SHA256_FIXED, ECDSA_P384_SHA384_FIXED, ED25519, RSA_PKCS1_2048_8192_SHA256,
    RSA_PKCS1_2048_8192_SHA384, RSA_PKCS1_2048_8192_SHA512, RSA_PSS_2048_8192_SHA256,
    RSA_PSS_2048_8192_SHA384, RSA_PSS_2048_8192_SHA512, RsaParameters, RsaPublicKeyComponents,
    UnparsedPublicKey, VerificationAlgorithm,
};

use crate::Ring;
use crate::signing::hmac;

/// The fewest bits of an RSA modulus ring checks a signature with.
pub const FEWEST_RSA_BITS: usize = 2048;

/// The most bits of an RSA modulus ring checks a signature with.
pub const MOST_RSA_BITS: usize = 8192;

/// The RSA verification of `algorithm`, where it is one.
fn rsa(algorithm: Algorithm) -> Option<&'static RsaParameters> {
    match algorithm {
        Algorithm::RsaPkcs1Sha256 => Some(&RSA_PKCS1_2048_8192_SHA256),
        Algorithm::RsaPkcs1Sha384 => Some(&RSA_PKCS1_2048_8192_SHA384),
        Algorithm::RsaPkcs1Sha512 => Some(&RSA_PKCS1_2048_8192_SHA512),
        Algorithm::RsaPssSha256 => Some(&RSA_PSS_2048_8192_SHA256),
        Algorithm::RsaPssSha384 => Some(&RSA_PSS_2048_8192_SHA384),
        Algorithm::RsaPssSha512 => Some(&RSA_PSS_2048_8192_SHA512),
        _ => None,
    }
}

/// The verification of `algorithm` over a key ring reads as bytes: an
/// elliptic curve point, or an Ed25519 key.
fn unparsed(algorithm: Algorithm) -> Option<&'static dyn VerificationAlgorithm> {
    match algorithm {
        Algorithm::EcdsaP256Sha256 => Some(&ECDSA_P256_SHA256_FIXED),
        Algorithm::EcdsaP384Sha384 => Some(&ECDSA_P384_SHA384_FIXED),
        Algorithm::Ed25519 => Some(&ED25519),
        _ => None,
    }
}

/// Whether `signature` is `key`'s of `message` under `algorithm`, which the
/// key is known to fit.
fn holds(
    algorithm: Algorithm,
    key: VerifyingKey<'_>,
    message: &[u8],
    signature: &[u8],
) -> Result<bool, CryptoError> {
    let unsupported = CryptoError::Unsupported { algorithm };
    let public = match key {
        VerifyingKey::Shared(shared) => {
            let hmac = hmac(algorithm).ok_or(unsupported)?;
            let key = hmac::Key::new(hmac, shared.secret().expose());
            return Ok(hmac::verify(&key, message, signature).is_ok());
        }
        VerifyingKey::Public(public) => public,
    };
    match public.material() {
        Material::Rsa { modulus, exponent } => {
            let parameters = rsa(algorithm).ok_or(unsupported)?;
            if !(FEWEST_RSA_BITS..=MOST_RSA_BITS).contains(&public.bits()) {
                return Err(CryptoError::Refused { name: None });
            }
            let components = RsaPublicKeyComponents {
                n: modulus,
                e: exponent,
            };
            Ok(components.verify(parameters, message, signature).is_ok())
        }
        Material::Ec { point, .. } => bytes(algorithm, point, message, signature),
        Material::Ed25519(key) => bytes(algorithm, key, message, signature),
        _ => Err(unsupported),
    }
}

/// Whether `signature` is the signature of `message` under `algorithm` by
/// the key ring reads as `key`.
fn bytes(
    algorithm: Algorithm,
    key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<bool, CryptoError> {
    let verification = unparsed(algorithm).ok_or(CryptoError::Unsupported { algorithm })?;
    Ok(UnparsedPublicKey::new(verification, key)
        .verify(message, signature)
        .is_ok())
}

impl Verifier for Ring {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(
            key.fitting(algorithm)
                .and_then(|key| holds(algorithm, key, message, signature)),
        )
    }
}

#[cfg(test)]
mod tests;

//! How each algorithm is carried out: which hash, which padding, which
//! curve.
//!
//! The algorithms and the kinds of key may grow in `lunarlight-crypto`, and
//! a build may leave a family of them out, so each is looked up in a table
//! here and never matched: one that is not in a table is one this build
//! does not carry out, and says so.

use lunarlight_crypto::Algorithm;
#[cfg(feature = "asymmetric")]
use lunarlight_crypto::KeyKind;
#[cfg(feature = "asymmetric")]
use lunarlight_crypto::{Material, PublicKey};

/// A hash of the SHA-2 family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hash {
    Sha256,
    Sha384,
    Sha512,
}

/// How an RSA signature is padded.
#[cfg(feature = "rsa")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Padding {
    /// RSASSA-PKCS1-v1_5.
    Pkcs1,
    /// RSASSA-PSS, salted with as many bytes as the hash has.
    Pss,
}

/// How a signature is made with a private key and checked with a public
/// one.
#[cfg(feature = "asymmetric")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scheme {
    #[cfg(feature = "rsa")]
    Rsa(Padding, Hash),
    #[cfg(feature = "ecdsa")]
    EcdsaP256,
    #[cfg(feature = "ecdsa")]
    EcdsaP384,
    #[cfg(feature = "ed25519")]
    Ed25519,
}

/// The hash of each HMAC.
const HMACS: [(Algorithm, Hash); 3] = [
    (Algorithm::HmacSha256, Hash::Sha256),
    (Algorithm::HmacSha384, Hash::Sha384),
    (Algorithm::HmacSha512, Hash::Sha512),
];

/// The scheme of each algorithm that signs with a private key, of those
/// whose feature is on.
#[cfg(feature = "asymmetric")]
const SCHEMES: &[(Algorithm, Scheme)] = &[
    #[cfg(feature = "rsa")]
    (
        Algorithm::RsaPkcs1Sha256,
        Scheme::Rsa(Padding::Pkcs1, Hash::Sha256),
    ),
    #[cfg(feature = "rsa")]
    (
        Algorithm::RsaPkcs1Sha384,
        Scheme::Rsa(Padding::Pkcs1, Hash::Sha384),
    ),
    #[cfg(feature = "rsa")]
    (
        Algorithm::RsaPkcs1Sha512,
        Scheme::Rsa(Padding::Pkcs1, Hash::Sha512),
    ),
    #[cfg(feature = "rsa")]
    (
        Algorithm::RsaPssSha256,
        Scheme::Rsa(Padding::Pss, Hash::Sha256),
    ),
    #[cfg(feature = "rsa")]
    (
        Algorithm::RsaPssSha384,
        Scheme::Rsa(Padding::Pss, Hash::Sha384),
    ),
    #[cfg(feature = "rsa")]
    (
        Algorithm::RsaPssSha512,
        Scheme::Rsa(Padding::Pss, Hash::Sha512),
    ),
    #[cfg(feature = "ecdsa")]
    (Algorithm::EcdsaP256Sha256, Scheme::EcdsaP256),
    #[cfg(feature = "ecdsa")]
    (Algorithm::EcdsaP384Sha384, Scheme::EcdsaP384),
    #[cfg(feature = "ed25519")]
    (Algorithm::Ed25519, Scheme::Ed25519),
];

/// The hash of the HMAC `algorithm` is, where it is one.
pub(crate) fn hmac(algorithm: Algorithm) -> Option<Hash> {
    HMACS
        .iter()
        .find(|(named, _)| *named == algorithm)
        .map(|(_, hash)| *hash)
}

/// How `algorithm` signs with a private key, where it does.
#[cfg(feature = "asymmetric")]
pub(crate) fn scheme(algorithm: Algorithm) -> Option<Scheme> {
    SCHEMES
        .iter()
        .find(|(named, _)| *named == algorithm)
        .map(|(_, scheme)| *scheme)
}

/// A scheme that signs with a key of the kind `kind`: the one to read such
/// a key by.
#[cfg(feature = "asymmetric")]
pub(crate) fn reading(kind: KeyKind) -> Option<Scheme> {
    SCHEMES
        .iter()
        .find(|(algorithm, _)| algorithm.key() == kind)
        .map(|(_, scheme)| *scheme)
}

/// The modulus and the public exponent of an RSA key.
#[cfg(feature = "rsa")]
pub(crate) fn rsa_numbers(key: &PublicKey) -> Option<(&[u8], &[u8])> {
    match key.material() {
        Material::Rsa { modulus, exponent } => Some((modulus, exponent)),
        _ => None,
    }
}

/// The point of an elliptic curve key.
#[cfg(feature = "ecdsa")]
pub(crate) fn point(key: &PublicKey) -> Option<&[u8]> {
    match key.material() {
        Material::Ec { point, .. } => Some(point),
        _ => None,
    }
}

/// The bytes of an Ed25519 key.
#[cfg(feature = "ed25519")]
pub(crate) fn ed25519(key: &PublicKey) -> Option<&[u8; lunarlight_crypto::ED25519_LENGTH]> {
    match key.material() {
        Material::Ed25519(key) => Some(key),
        _ => None,
    }
}

#[cfg(test)]
mod tests;

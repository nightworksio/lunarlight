//! How each algorithm is carried out: which hash, which padding, which
//! curve.
//!
//! The algorithms and the kinds of key may grow in `lunarlight-crypto`, so
//! each is looked up in a table here and never matched: one that is not in
//! a table is one this implementation does not carry out, and says so.

use lunarlight_crypto::{Algorithm, KeyKind, Material, PublicKey};

/// A hash of the SHA-2 family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hash {
    Sha256,
    Sha384,
    Sha512,
}

/// How an RSA signature is padded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Padding {
    /// RSASSA-PKCS1-v1_5.
    Pkcs1,
    /// RSASSA-PSS, salted with as many bytes as the hash has.
    Pss,
}

/// How a signature is made with a private key and checked with a public
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scheme {
    Rsa(Padding, Hash),
    EcdsaP256,
    EcdsaP384,
    Ed25519,
}

/// The hash of each HMAC.
const HMACS: [(Algorithm, Hash); 3] = [
    (Algorithm::HmacSha256, Hash::Sha256),
    (Algorithm::HmacSha384, Hash::Sha384),
    (Algorithm::HmacSha512, Hash::Sha512),
];

/// The scheme of each algorithm that signs with a private key.
const SCHEMES: [(Algorithm, Scheme); 9] = [
    (
        Algorithm::RsaPkcs1Sha256,
        Scheme::Rsa(Padding::Pkcs1, Hash::Sha256),
    ),
    (
        Algorithm::RsaPkcs1Sha384,
        Scheme::Rsa(Padding::Pkcs1, Hash::Sha384),
    ),
    (
        Algorithm::RsaPkcs1Sha512,
        Scheme::Rsa(Padding::Pkcs1, Hash::Sha512),
    ),
    (
        Algorithm::RsaPssSha256,
        Scheme::Rsa(Padding::Pss, Hash::Sha256),
    ),
    (
        Algorithm::RsaPssSha384,
        Scheme::Rsa(Padding::Pss, Hash::Sha384),
    ),
    (
        Algorithm::RsaPssSha512,
        Scheme::Rsa(Padding::Pss, Hash::Sha512),
    ),
    (Algorithm::EcdsaP256Sha256, Scheme::EcdsaP256),
    (Algorithm::EcdsaP384Sha384, Scheme::EcdsaP384),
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
pub(crate) fn scheme(algorithm: Algorithm) -> Option<Scheme> {
    SCHEMES
        .iter()
        .find(|(named, _)| *named == algorithm)
        .map(|(_, scheme)| *scheme)
}

/// A scheme that signs with a key of the kind `kind`: the one to read such
/// a key by.
pub(crate) fn reading(kind: KeyKind) -> Option<Scheme> {
    SCHEMES
        .iter()
        .find(|(algorithm, _)| algorithm.key() == kind)
        .map(|(_, scheme)| *scheme)
}

/// The modulus and the public exponent of an RSA key.
pub(crate) fn rsa_numbers(key: &PublicKey) -> Option<(&[u8], &[u8])> {
    match key.material() {
        Material::Rsa { modulus, exponent } => Some((modulus, exponent)),
        _ => None,
    }
}

/// The point of an elliptic curve key.
pub(crate) fn point(key: &PublicKey) -> Option<&[u8]> {
    match key.material() {
        Material::Ec { point, .. } => Some(point),
        _ => None,
    }
}

/// The bytes of an Ed25519 key.
pub(crate) fn ed25519(key: &PublicKey) -> Option<&[u8; lunarlight_crypto::ED25519_LENGTH]> {
    match key.material() {
        Material::Ed25519(key) => Some(key),
        _ => None,
    }
}

/// Calls the function `$function` with the SHA-2 hash `$hash` names as its
/// type.
macro_rules! with_hash {
    ($hash:expr, $function:ident($($argument:expr),*)) => {
        match $hash {
            $crate::scheme::Hash::Sha256 => $function::<sha2::Sha256>($($argument),*),
            $crate::scheme::Hash::Sha384 => $function::<sha2::Sha384>($($argument),*),
            $crate::scheme::Hash::Sha512 => $function::<sha2::Sha512>($($argument),*),
        }
    };
}
pub(crate) use with_hash;

#[cfg(test)]
mod tests;

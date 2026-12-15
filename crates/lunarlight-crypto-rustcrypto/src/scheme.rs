//! How each algorithm is carried out: which hash, which padding, which
//! curve.
//!
//! The algorithms and the kinds of key may grow in `lunarlight-crypto`, and
//! a build may leave a family of them out, so each is looked up in a table
//! here and never matched: one that is not in a table is one this build
//! does not carry out, and says so.

use lunarlight_crypto::Algorithm;
#[cfg(any(
    feature = "ecdsa",
    feature = "ed25519",
    feature = "ml-dsa",
    feature = "rsa"
))]
use lunarlight_crypto::{KeyKind, Material, PublicKey};

/// A hash of the SHA-2 family, which an RSA or ECDSA signature is made
/// over. An HMAC's is `lunarlight-crypto`'s, which computes it.
#[cfg(any(feature = "ecdsa", feature = "rsa"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hash {
    Sha256,
    Sha384,
    /// RSA's alone among the schemes: no ECDSA algorithm signs over it.
    #[cfg(feature = "rsa")]
    Sha512,
}

#[cfg(feature = "ecdsa")]
impl Hash {
    /// The digest of `message` under the hash.
    pub(crate) fn digest(self, message: &[u8]) -> Vec<u8> {
        use sha2::Digest as _;
        match self {
            Self::Sha256 => sha2::Sha256::digest(message).to_vec(),
            Self::Sha384 => sha2::Sha384::digest(message).to_vec(),
            #[cfg(feature = "rsa")]
            Self::Sha512 => sha2::Sha512::digest(message).to_vec(),
        }
    }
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
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scheme {
    #[cfg(feature = "rsa")]
    Rsa(Padding, Hash),
    #[cfg(feature = "ecdsa")]
    EcdsaP256(Hash),
    #[cfg(feature = "ecdsa")]
    EcdsaP384(Hash),
    #[cfg(feature = "ed25519")]
    Ed25519,
}

/// How a signature of an algorithm that is checked and never made is
/// checked.
#[cfg(any(feature = "ml-dsa", feature = "sha1"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    /// RSASSA-PKCS1-v1_5 over SHA-1.
    #[cfg(feature = "sha1")]
    RsaSha1,
    /// ML-DSA, of the parameter set its key's kind names.
    #[cfg(feature = "ml-dsa")]
    MlDsa,
}

/// The hash of each HMAC, which `lunarlight-crypto` computes.
const HMACS: [(Algorithm, lunarlight_crypto::Hash); 3] = [
    (Algorithm::HmacSha256, lunarlight_crypto::Hash::Sha256),
    (Algorithm::HmacSha384, lunarlight_crypto::Hash::Sha384),
    (Algorithm::HmacSha512, lunarlight_crypto::Hash::Sha512),
];

/// The scheme of each algorithm that signs with a private key, of those
/// whose feature is on.
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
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
    (Algorithm::EcdsaP256Sha256, Scheme::EcdsaP256(Hash::Sha256)),
    #[cfg(feature = "ecdsa")]
    (Algorithm::EcdsaP256Sha384, Scheme::EcdsaP256(Hash::Sha384)),
    #[cfg(feature = "ecdsa")]
    (Algorithm::EcdsaP384Sha256, Scheme::EcdsaP384(Hash::Sha256)),
    #[cfg(feature = "ecdsa")]
    (Algorithm::EcdsaP384Sha384, Scheme::EcdsaP384(Hash::Sha384)),
    #[cfg(feature = "ed25519")]
    (Algorithm::Ed25519, Scheme::Ed25519),
];

/// How each algorithm that is checked and never made is checked, of those
/// whose feature is on.
#[cfg(any(feature = "ml-dsa", feature = "sha1"))]
const CHECKS: &[(Algorithm, Check)] = &[
    #[cfg(feature = "sha1")]
    (Algorithm::RsaPkcs1Sha1, Check::RsaSha1),
    #[cfg(feature = "ml-dsa")]
    (Algorithm::MlDsa44, Check::MlDsa),
    #[cfg(feature = "ml-dsa")]
    (Algorithm::MlDsa65, Check::MlDsa),
    #[cfg(feature = "ml-dsa")]
    (Algorithm::MlDsa87, Check::MlDsa),
];

/// How a signature of `algorithm` is checked, where it is one that is
/// checked and never made.
#[cfg(any(feature = "ml-dsa", feature = "sha1"))]
pub(crate) fn check(algorithm: Algorithm) -> Option<Check> {
    CHECKS
        .iter()
        .find(|(named, _)| *named == algorithm)
        .map(|(_, check)| *check)
}

/// The hash of the HMAC `algorithm` is, where it is one.
pub(crate) fn hmac(algorithm: Algorithm) -> Option<lunarlight_crypto::Hash> {
    HMACS
        .iter()
        .find(|(named, _)| *named == algorithm)
        .map(|(_, hash)| *hash)
}

/// How `algorithm` signs with a private key, where it does.
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
pub(crate) fn scheme(algorithm: Algorithm) -> Option<Scheme> {
    SCHEMES
        .iter()
        .find(|(named, _)| *named == algorithm)
        .map(|(_, scheme)| *scheme)
}

/// A scheme that signs with a key of the kind `kind`: the one to read such
/// a key by.
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "rsa"))]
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

/// The kind of an ML-DSA key, which names its parameter set, and its
/// bytes.
#[cfg(feature = "ml-dsa")]
pub(crate) fn ml_dsa(key: &PublicKey) -> Option<(KeyKind, &[u8])> {
    match key.material() {
        Material::MlDsa { kind, key } => Some((kind, key)),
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

//! How WebCrypto signs and checks under each algorithm, and which of them it
//! carries out here: plain Rust, which the tests run on any target. What
//! WebCrypto is handed for each is written beside the calls, in `signing`.

use lunarlight_crypto::{Algorithm, Curve, Hash, KeyKind};

/// How WebCrypto signs and checks under an algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scheme {
    /// HMAC over the hash.
    Hmac(Hash),
    /// RSA with PKCS#1 v1.5 padding, over the hash.
    Pkcs1(Hash),
    /// RSA with PSS padding, over the hash and salted with its length.
    Pss(Hash),
    /// ECDSA on the curve, over the hash.
    Ecdsa(Curve, Hash),
    /// Ed25519, which hashes the message itself.
    Ed25519,
}

impl Scheme {
    /// The scheme of `algorithm`, where WebCrypto carries it out here: every
    /// algorithm but ML-DSA, and RSA over SHA-1 only in a build that turns
    /// on `sha1`.
    pub(crate) const fn of(algorithm: Algorithm) -> Option<Self> {
        Some(match algorithm {
            Algorithm::HmacSha256 => Self::Hmac(Hash::Sha256),
            Algorithm::HmacSha384 => Self::Hmac(Hash::Sha384),
            Algorithm::HmacSha512 => Self::Hmac(Hash::Sha512),
            Algorithm::RsaPkcs1Sha256 => Self::Pkcs1(Hash::Sha256),
            Algorithm::RsaPkcs1Sha384 => Self::Pkcs1(Hash::Sha384),
            Algorithm::RsaPkcs1Sha512 => Self::Pkcs1(Hash::Sha512),
            // A build without `sha1` has no arm for it, so it falls to `None`.
            #[cfg(feature = "sha1")]
            Algorithm::RsaPkcs1Sha1 => Self::Pkcs1(Hash::Sha1),
            Algorithm::RsaPssSha256 => Self::Pss(Hash::Sha256),
            Algorithm::RsaPssSha384 => Self::Pss(Hash::Sha384),
            Algorithm::RsaPssSha512 => Self::Pss(Hash::Sha512),
            Algorithm::EcdsaP256Sha256 => Self::Ecdsa(Curve::P256, Hash::Sha256),
            Algorithm::EcdsaP256Sha384 => Self::Ecdsa(Curve::P256, Hash::Sha384),
            Algorithm::EcdsaP384Sha256 => Self::Ecdsa(Curve::P384, Hash::Sha256),
            Algorithm::EcdsaP384Sha384 => Self::Ecdsa(Curve::P384, Hash::Sha384),
            Algorithm::Ed25519 => Self::Ed25519,
            _ => return None,
        })
    }

    /// The scheme a private key of `kind` is imported as to read its public
    /// half: any of its kind, as the half is the same under each.
    pub(crate) const fn reading(kind: KeyKind) -> Option<Self> {
        match kind {
            KeyKind::Rsa => Some(Self::Pkcs1(Hash::Sha256)),
            KeyKind::Ec(curve) => Some(Self::Ecdsa(curve, Hash::Sha256)),
            KeyKind::Ed25519 => Some(Self::Ed25519),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;

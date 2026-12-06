//! The signature algorithms, and the kinds of key each one takes.

use std::fmt;

/// An elliptic curve a key is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Curve {
    /// NIST P-256, `secp256r1`.
    P256,
    /// NIST P-384, `secp384r1`.
    P384,
}

impl Curve {
    /// The name a JWK's `crv` gives the curve (RFC 7518, section 6.2.1.1).
    #[must_use]
    pub const fn jwk(self) -> &'static str {
        match self {
            Self::P256 => "P-256",
            Self::P384 => "P-384",
        }
    }

    /// The bytes of one coordinate of a point, and of a private key, on the
    /// curve.
    #[must_use]
    pub const fn length(self) -> usize {
        match self {
            Self::P256 => 32,
            Self::P384 => 48,
        }
    }

    /// The curve a JWK's `crv` names.
    pub(crate) fn from_jwk(name: &str) -> Option<Self> {
        [Self::P256, Self::P384]
            .into_iter()
            .find(|curve| curve.jwk() == name)
    }
}

/// The kind of key a signature is made or checked with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum KeyKind {
    /// A secret both sides hold, for an HMAC.
    Shared,
    /// An RSA key.
    Rsa,
    /// An elliptic curve key, for ECDSA on its curve.
    Ec(Curve),
    /// An Ed25519 key.
    Ed25519,
}

impl KeyKind {
    /// The kind's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as. A curve is part of it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Rsa => "rsa",
            Self::Ec(Curve::P256) => "ec_p256",
            Self::Ec(Curve::P384) => "ec_p384",
            Self::Ed25519 => "ed25519",
        }
    }
}

impl fmt::Display for KeyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shared => f.write_str("a shared secret"),
            Self::Rsa => f.write_str("an RSA key"),
            Self::Ec(curve) => write!(f, "an EC key on {}", curve.jwk()),
            Self::Ed25519 => f.write_str("an Ed25519 key"),
        }
    }
}

/// A signature algorithm.
///
/// The set is what JWS (RFC 7518 and RFC 8037) and HTTP Message Signatures
/// (RFC 9421) sign with, so a token and a signed request name their
/// algorithm in it. An ECDSA signature is the two integers `r` and `s`, each
/// at the full length of the curve, one after the other, as both of those
/// write it; a reader of a format that writes it as DER converts it at its
/// own edge, with [`Curve::signature_from_der`]. An RSA-PSS signature is salted with as many bytes as its hash
/// has, and masked with MGF1 over the same hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Algorithm {
    /// HMAC over SHA-256.
    HmacSha256,
    /// HMAC over SHA-384.
    HmacSha384,
    /// HMAC over SHA-512.
    HmacSha512,
    /// RSASSA-PKCS1-v1_5 over SHA-256.
    RsaPkcs1Sha256,
    /// RSASSA-PKCS1-v1_5 over SHA-384.
    RsaPkcs1Sha384,
    /// RSASSA-PKCS1-v1_5 over SHA-512.
    RsaPkcs1Sha512,
    /// RSASSA-PSS over SHA-256.
    RsaPssSha256,
    /// RSASSA-PSS over SHA-384.
    RsaPssSha384,
    /// RSASSA-PSS over SHA-512.
    RsaPssSha512,
    /// ECDSA on P-256 over SHA-256.
    EcdsaP256Sha256,
    /// ECDSA on P-384 over SHA-384.
    EcdsaP384Sha384,
    /// Ed25519, which hashes the message itself.
    Ed25519,
}

impl Algorithm {
    /// Every algorithm, in the order they are declared.
    pub const ALL: [Self; 12] = [
        Self::HmacSha256,
        Self::HmacSha384,
        Self::HmacSha512,
        Self::RsaPkcs1Sha256,
        Self::RsaPkcs1Sha384,
        Self::RsaPkcs1Sha512,
        Self::RsaPssSha256,
        Self::RsaPssSha384,
        Self::RsaPssSha512,
        Self::EcdsaP256Sha256,
        Self::EcdsaP384Sha384,
        Self::Ed25519,
    ];

    /// The kind of key the algorithm signs and verifies with.
    #[must_use]
    pub const fn key(self) -> KeyKind {
        match self {
            Self::HmacSha256 | Self::HmacSha384 | Self::HmacSha512 => KeyKind::Shared,
            Self::RsaPkcs1Sha256
            | Self::RsaPkcs1Sha384
            | Self::RsaPkcs1Sha512
            | Self::RsaPssSha256
            | Self::RsaPssSha384
            | Self::RsaPssSha512 => KeyKind::Rsa,
            Self::EcdsaP256Sha256 => KeyKind::Ec(Curve::P256),
            Self::EcdsaP384Sha384 => KeyKind::Ec(Curve::P384),
            Self::Ed25519 => KeyKind::Ed25519,
        }
    }

    /// The name JWS gives the algorithm in a header's `alg` and a JWK's
    /// `alg` (RFC 7518, section 3.1; RFC 8037, section 3.1).
    #[must_use]
    pub const fn jws(self) -> &'static str {
        match self {
            Self::HmacSha256 => "HS256",
            Self::HmacSha384 => "HS384",
            Self::HmacSha512 => "HS512",
            Self::RsaPkcs1Sha256 => "RS256",
            Self::RsaPkcs1Sha384 => "RS384",
            Self::RsaPkcs1Sha512 => "RS512",
            Self::RsaPssSha256 => "PS256",
            Self::RsaPssSha384 => "PS384",
            Self::RsaPssSha512 => "PS512",
            Self::EcdsaP256Sha256 => "ES256",
            Self::EcdsaP384Sha384 => "ES384",
            Self::Ed25519 => "EdDSA",
        }
    }

    /// The algorithm JWS names `name`. The names are compared as they are
    /// written, as RFC 7515 compares them.
    ///
    /// `Ed25519` is read as well as `EdDSA`: RFC 9864 names the algorithm by
    /// its curve, where `EdDSA` leaves the curve to the key.
    #[must_use]
    pub fn from_jws(name: &str) -> Option<Self> {
        if name == "Ed25519" {
            return Some(Self::Ed25519);
        }
        Self::ALL
            .into_iter()
            .find(|algorithm| algorithm.jws() == name)
    }

    /// The name HTTP Message Signatures give the algorithm in a signature's
    /// `alg` parameter (RFC 9421, section 6.2.2), where its registry has one.
    #[must_use]
    pub const fn http(self) -> Option<&'static str> {
        match self {
            Self::HmacSha256 => Some("hmac-sha256"),
            Self::RsaPkcs1Sha256 => Some("rsa-v1_5-sha256"),
            Self::RsaPssSha512 => Some("rsa-pss-sha512"),
            Self::EcdsaP256Sha256 => Some("ecdsa-p256-sha256"),
            Self::EcdsaP384Sha384 => Some("ecdsa-p384-sha384"),
            Self::Ed25519 => Some("ed25519"),
            Self::HmacSha384
            | Self::HmacSha512
            | Self::RsaPkcs1Sha384
            | Self::RsaPkcs1Sha512
            | Self::RsaPssSha256
            | Self::RsaPssSha384 => None,
        }
    }

    /// The algorithm HTTP Message Signatures name `name`.
    #[must_use]
    pub fn from_http(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|algorithm| algorithm.http() == Some(name))
    }

    /// Whether a key of the kind `kind` is one the algorithm takes.
    #[must_use]
    pub fn fits(self, kind: KeyKind) -> bool {
        self.key() == kind
    }
}

/// The algorithm is shown by its JWS name, which every reader of a token
/// knows.
impl fmt::Display for Algorithm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.jws())
    }
}

#[cfg(test)]
mod tests;

//! The signature algorithms, and the kinds of key each one takes.

use lunarlight_said::Message;

use crate::messages;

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
    /// An ML-DSA-44 key (FIPS 204), of 1312 bytes.
    MlDsa44,
    /// An ML-DSA-65 key, of 1952 bytes.
    MlDsa65,
    /// An ML-DSA-87 key, of 2592 bytes.
    MlDsa87,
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
            Self::MlDsa44 => "ml_dsa_44",
            Self::MlDsa65 => "ml_dsa_65",
            Self::MlDsa87 => "ml_dsa_87",
        }
    }
}

impl KeyKind {
    /// The kind, as a message names it.
    fn message(self) -> Message<'static> {
        match self {
            Self::Shared => messages::kind_shared(),
            Self::Rsa => messages::kind_named("RSA"),
            Self::Ec(curve) => messages::kind_ec(curve.jwk()),
            Self::Ed25519 => messages::kind_named("Ed25519"),
            Self::MlDsa44 => messages::kind_named("ML-DSA-44"),
            Self::MlDsa65 => messages::kind_named("ML-DSA-65"),
            Self::MlDsa87 => messages::kind_named("ML-DSA-87"),
        }
    }
}

lunarlight_said::says!(KeyKind);

/// A signature algorithm.
///
/// The set is what JWS (RFC 7518 and RFC 8037), HTTP Message Signatures
/// (RFC 9421), COSE (RFC 9053) and X.509 certificates sign with, so a
/// token, a signed request, a passkey and a certificate name their
/// algorithm in it. An ECDSA signature is the two integers `r` and `s`, each
/// at the full length of the curve, one after the other, as JWS and HTTP
/// Message Signatures write it; a reader of a format that writes it as DER
/// converts it at its own edge, with [`Curve::signature_from_der`]. An
/// RSA-PSS signature is salted with as many bytes as its hash has, and
/// masked with MGF1 over the same hash. An ML-DSA signature (FIPS 204) is
/// of the message itself, with an empty context, as COSE and X.509 make
/// one.
///
/// Two of them are checked and never made here, as [`Algorithm::signs`]
/// says: RSA over SHA-1, whose collisions are within reach, which a TPM
/// still attests with, and ML-DSA, whose private keys are not read here.
/// Neither has a JWS name, so no token can ask for one; a caller that reads
/// a COSE algorithm opts in to SHA-1 by accepting it.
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
    /// RSASSA-PKCS1-v1_5 over SHA-1, checked and never made: a TPM's
    /// attestation is still signed with it (RFC 8812).
    RsaPkcs1Sha1,
    /// RSASSA-PSS over SHA-256.
    RsaPssSha256,
    /// RSASSA-PSS over SHA-384.
    RsaPssSha384,
    /// RSASSA-PSS over SHA-512.
    RsaPssSha512,
    /// ECDSA on P-256 over SHA-256.
    EcdsaP256Sha256,
    /// ECDSA on P-256 over SHA-384, whose hash is cut to the curve's 256
    /// bits, as a certificate may be signed.
    EcdsaP256Sha384,
    /// ECDSA on P-384 over SHA-256, as a certificate may be signed: Apple's
    /// attestation chain has one.
    EcdsaP384Sha256,
    /// ECDSA on P-384 over SHA-384.
    EcdsaP384Sha384,
    /// Ed25519, which hashes the message itself.
    Ed25519,
    /// ML-DSA-44 (FIPS 204), checked and never made here.
    MlDsa44,
    /// ML-DSA-65, checked and never made here.
    MlDsa65,
    /// ML-DSA-87, checked and never made here.
    MlDsa87,
}

impl Algorithm {
    /// Every algorithm, in the order they are declared.
    pub const ALL: [Self; 18] = [
        Self::HmacSha256,
        Self::HmacSha384,
        Self::HmacSha512,
        Self::RsaPkcs1Sha256,
        Self::RsaPkcs1Sha384,
        Self::RsaPkcs1Sha512,
        Self::RsaPkcs1Sha1,
        Self::RsaPssSha256,
        Self::RsaPssSha384,
        Self::RsaPssSha512,
        Self::EcdsaP256Sha256,
        Self::EcdsaP256Sha384,
        Self::EcdsaP384Sha256,
        Self::EcdsaP384Sha384,
        Self::Ed25519,
        Self::MlDsa44,
        Self::MlDsa65,
        Self::MlDsa87,
    ];

    /// The kind of key the algorithm signs and verifies with.
    #[must_use]
    pub const fn key(self) -> KeyKind {
        match self {
            Self::HmacSha256 | Self::HmacSha384 | Self::HmacSha512 => KeyKind::Shared,
            Self::RsaPkcs1Sha256
            | Self::RsaPkcs1Sha384
            | Self::RsaPkcs1Sha512
            | Self::RsaPkcs1Sha1
            | Self::RsaPssSha256
            | Self::RsaPssSha384
            | Self::RsaPssSha512 => KeyKind::Rsa,
            Self::EcdsaP256Sha256 | Self::EcdsaP256Sha384 => KeyKind::Ec(Curve::P256),
            Self::EcdsaP384Sha256 | Self::EcdsaP384Sha384 => KeyKind::Ec(Curve::P384),
            Self::Ed25519 => KeyKind::Ed25519,
            Self::MlDsa44 => KeyKind::MlDsa44,
            Self::MlDsa65 => KeyKind::MlDsa65,
            Self::MlDsa87 => KeyKind::MlDsa87,
        }
    }

    /// Whether a signature is made under the algorithm here, and not only
    /// checked: neither RSA over SHA-1, which nothing new is signed with,
    /// nor ML-DSA, whose private keys are not read here, is made.
    #[must_use]
    pub const fn signs(self) -> bool {
        !matches!(
            self,
            Self::RsaPkcs1Sha1 | Self::MlDsa44 | Self::MlDsa65 | Self::MlDsa87
        )
    }

    /// The name JWS gives the algorithm in a header's `alg` and a JWK's
    /// `alg` (RFC 7518, section 3.1; RFC 8037, section 3.1), where it has
    /// one. ECDSA with the hash of another curve, RSA over SHA-1 and ML-DSA
    /// have none, so no token is signed or checked with them.
    #[must_use]
    pub const fn jws(self) -> Option<&'static str> {
        match self {
            Self::HmacSha256 => Some("HS256"),
            Self::HmacSha384 => Some("HS384"),
            Self::HmacSha512 => Some("HS512"),
            Self::RsaPkcs1Sha256 => Some("RS256"),
            Self::RsaPkcs1Sha384 => Some("RS384"),
            Self::RsaPkcs1Sha512 => Some("RS512"),
            Self::RsaPssSha256 => Some("PS256"),
            Self::RsaPssSha384 => Some("PS384"),
            Self::RsaPssSha512 => Some("PS512"),
            Self::EcdsaP256Sha256 => Some("ES256"),
            Self::EcdsaP384Sha384 => Some("ES384"),
            Self::Ed25519 => Some("EdDSA"),
            Self::RsaPkcs1Sha1
            | Self::EcdsaP256Sha384
            | Self::EcdsaP384Sha256
            | Self::MlDsa44
            | Self::MlDsa65
            | Self::MlDsa87 => None,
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
            .find(|algorithm| algorithm.jws() == Some(name))
    }

    /// The number COSE gives the algorithm in a key's `alg` and a
    /// signature's header (RFC 9053, RFC 8812, and RFC 9964 for ML-DSA),
    /// where it has one.
    ///
    /// ECDSA is named as a passkey names it, by the hash: `-7` on P-256 and
    /// `-35` on P-384, each of which a key on the other curve does not fit.
    #[must_use]
    pub const fn cose(self) -> Option<i64> {
        match self {
            Self::HmacSha256 => Some(5),
            Self::HmacSha384 => Some(6),
            Self::HmacSha512 => Some(7),
            Self::RsaPkcs1Sha256 => Some(-257),
            Self::RsaPkcs1Sha384 => Some(-258),
            Self::RsaPkcs1Sha512 => Some(-259),
            Self::RsaPkcs1Sha1 => Some(-65535),
            Self::RsaPssSha256 => Some(-37),
            Self::RsaPssSha384 => Some(-38),
            Self::RsaPssSha512 => Some(-39),
            Self::EcdsaP256Sha256 => Some(-7),
            Self::EcdsaP384Sha384 => Some(-35),
            Self::Ed25519 => Some(-8),
            Self::MlDsa44 => Some(-48),
            Self::MlDsa65 => Some(-49),
            Self::MlDsa87 => Some(-50),
            Self::EcdsaP256Sha384 | Self::EcdsaP384Sha256 => None,
        }
    }

    /// The algorithm COSE numbers `number`.
    ///
    /// The numbers RFC 9864 gives an algorithm by its curve are read as
    /// well: `-9` for ECDSA on P-256 over SHA-256, `-51` on P-384 over
    /// SHA-384, and `-19` for Ed25519.
    #[must_use]
    pub fn from_cose(number: i64) -> Option<Self> {
        match number {
            -9 => Some(Self::EcdsaP256Sha256),
            -51 => Some(Self::EcdsaP384Sha384),
            -19 => Some(Self::Ed25519),
            _ => Self::ALL
                .into_iter()
                .find(|algorithm| algorithm.cose() == Some(number)),
        }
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
            | Self::RsaPkcs1Sha1
            | Self::RsaPssSha256
            | Self::RsaPssSha384
            | Self::EcdsaP256Sha384
            | Self::EcdsaP384Sha256
            | Self::MlDsa44
            | Self::MlDsa65
            | Self::MlDsa87 => None,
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

impl Algorithm {
    /// The algorithm by its JWS name, which every reader of a token knows,
    /// and one without by the name COSE gives it, or as the ECDSA it is.
    fn message(self) -> Message<'static> {
        messages::algorithm_named(match self {
            Self::EcdsaP256Sha384 => return messages::algorithm_on_curve("ES384", "P-256"),
            Self::EcdsaP384Sha256 => return messages::algorithm_on_curve("ES256", "P-384"),
            Self::RsaPkcs1Sha1 => "RS1",
            Self::MlDsa44 => "ML-DSA-44",
            Self::MlDsa65 => "ML-DSA-65",
            Self::MlDsa87 => "ML-DSA-87",
            Self::HmacSha256
            | Self::HmacSha384
            | Self::HmacSha512
            | Self::RsaPkcs1Sha256
            | Self::RsaPkcs1Sha384
            | Self::RsaPkcs1Sha512
            | Self::RsaPssSha256
            | Self::RsaPssSha384
            | Self::RsaPssSha512
            | Self::EcdsaP256Sha256
            | Self::EcdsaP384Sha384
            | Self::Ed25519 => self.jws().unwrap_or_default(),
        })
    }
}

lunarlight_said::says!(Algorithm);

#[cfg(test)]
mod tests;

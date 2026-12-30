//! A public key, read from the forms it is published in and written back.

use std::fmt;

use lunarlight_encoding::encode_base64url;

use crate::algorithm::{Curve, KeyKind};
use crate::der::{self, BIT_STRING, NULL, OID, Reader, SEQUENCE};
use crate::error::{KeyError, Reason};
use crate::pem;

/// The bytes of an Ed25519 public key.
pub const ED25519_LENGTH: usize = 32;

/// The bytes of an ML-DSA-44 public key (FIPS 204, section 4).
pub const ML_DSA_44_LENGTH: usize = 1312;

/// The bytes of an ML-DSA-65 public key.
pub const ML_DSA_65_LENGTH: usize = 1952;

/// The bytes of an ML-DSA-87 public key.
pub const ML_DSA_87_LENGTH: usize = 2592;

/// The most bytes an RSA modulus is read with: 16384 bits, twice what any
/// library signs with. A longer one is refused before any arithmetic is
/// asked of it.
pub const MOST_RSA_BYTES: usize = 2048;

/// The fewest bits of an RSA modulus a signature is made or checked with:
/// RFC 7518 asks for 2048 at least, in section 3.3.
pub const FEWEST_RSA_BITS: usize = 2048;

/// The most bits of an RSA modulus a signature is made or checked with. Every
/// bit more is work for whoever checks a signature, and no library signs
/// with more.
pub const MOST_RSA_BITS: usize = 8192;

/// The largest public exponent of an RSA key a signature is checked with:
/// 2^33 - 1, as the libraries take it. Every bit more is work for whoever
/// checks a signature.
const LARGEST_EXPONENT: u64 = u64::MAX >> 31;

/// The most bytes of DER a key is read from. An RSA private key of the
/// longest modulus fits several times over.
pub const MOST_KEY_BYTES: usize = 32 * 1024;

/// The most bytes of text a key is read from: a PEM block or a JWK. Twice
/// [`MOST_KEY_BYTES`], because base64 takes a third more room than the bytes
/// it holds, and its lines more, so that every key that is read as DER is
/// read again from the PEM it is written as.
pub const MOST_TEXT_BYTES: usize = 2 * MOST_KEY_BYTES;

/// The first byte of an elliptic curve point written with both of its
/// coordinates, which is how a JWK and every library write one.
const UNCOMPRESSED: u8 = 0x04;

/// A public key: what checks a signature, and what is published so that
/// others can.
///
/// It is read from a `SubjectPublicKeyInfo`, an RSA key's PKCS#1, either of
/// those in PEM, a JWK ([`Jwk`](crate::Jwk)) or a COSE key
/// ([`PublicKey::from_cose`]), and it is written back as each of them but
/// the last. Two keys are equal where they are the same key, however each
/// was written. An ML-DSA key has no JWK here, as JWS names no algorithm
/// of it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PublicKey(Public);

/// What a public key is, by its kind.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Public {
    Ed25519([u8; ED25519_LENGTH]),
    Rsa { modulus: Vec<u8>, exponent: Vec<u8> },
    Ec { curve: Curve, point: Vec<u8> },
    MlDsa { kind: KeyKind, key: Vec<u8> },
}

/// The numbers a public key is, for the implementation that checks
/// signatures with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Material<'a> {
    /// An Ed25519 key's 32 bytes.
    Ed25519(&'a [u8; ED25519_LENGTH]),
    /// An RSA key's modulus and public exponent, each big-endian without
    /// leading zeros.
    Rsa {
        /// The modulus.
        modulus: &'a [u8],
        /// The public exponent.
        exponent: &'a [u8],
    },
    /// An elliptic curve key's point, with both of its coordinates: `0x04`,
    /// then `x` and `y` at the full length of the curve.
    Ec {
        /// The curve.
        curve: Curve,
        /// The point.
        point: &'a [u8],
    },
    /// An ML-DSA key, as FIPS 204 encodes one: `ρ` and `t1`.
    MlDsa {
        /// The parameter set, as the kind of the key.
        kind: KeyKind,
        /// The encoded key.
        key: &'a [u8],
    },
}

impl PublicKey {
    /// The Ed25519 key whose 32 bytes are `key`.
    ///
    /// # Errors
    ///
    /// Where `key` is not 32 bytes long.
    pub fn ed25519(key: &[u8]) -> Result<Self, KeyError> {
        key.try_into()
            .map(|key| Self(Public::Ed25519(key)))
            .map_err(|_| Reason::Invalid.into())
    }

    /// The ML-DSA key of the kind `kind` that FIPS 204 encodes as `key`.
    ///
    /// # Errors
    ///
    /// [`Reason::Unsupported`] where `kind` is not one of ML-DSA's, and
    /// [`Reason::Invalid`] where `key` is not as long as a key of it.
    pub fn ml_dsa(kind: KeyKind, key: &[u8]) -> Result<Self, KeyError> {
        let length = ml_dsa_length(kind).ok_or(Reason::Unsupported)?;
        if key.len() != length {
            return Err(Reason::Invalid.into());
        }
        Ok(Self(Public::MlDsa {
            kind,
            key: key.to_vec(),
        }))
    }

    /// The RSA key of the big-endian `modulus` and public `exponent`.
    ///
    /// Leading zero bytes add nothing to either and are taken off, so a key
    /// padded with zeros is the same key and no longer than it is.
    ///
    /// # Errors
    ///
    /// Where either is zero, the exponent is longer than the modulus, or the
    /// modulus is longer than [`MOST_RSA_BYTES`].
    pub fn rsa(modulus: &[u8], exponent: &[u8]) -> Result<Self, KeyError> {
        let modulus = significant(modulus);
        let exponent = significant(exponent);
        if modulus.len() > MOST_RSA_BYTES {
            return Err(Reason::TooLarge.into());
        }
        if modulus.is_empty() || exponent.is_empty() || exponent.len() > modulus.len() {
            return Err(Reason::Invalid.into());
        }
        Ok(Self(Public::Rsa {
            modulus: modulus.to_vec(),
            exponent: exponent.to_vec(),
        }))
    }

    /// Whether a signature is made or checked with the key at all: an RSA
    /// key is taken where its modulus is odd and of [`FEWEST_RSA_BITS`] to
    /// [`MOST_RSA_BITS`] bits, and its exponent odd, above 1 and at most
    /// 2^33 - 1. A key of another kind holds to no bound here.
    ///
    /// A key that is read is not therefore one to check with: an even
    /// modulus is no RSA key, an exponent of 1 makes everything its own
    /// signature, and a short key is forged. A caller tells such a key from
    /// a signature that does not hold by asking this before there is one.
    #[must_use]
    pub fn takes(&self) -> bool {
        self.takes_from(FEWEST_RSA_BITS)
    }

    /// Whether a signature is made or checked with the key, as [`takes`]
    /// says, with RSA keys of `fewest_bits` bits and more: a rule about key
    /// sizes is the caller's, one that has promised to take what another
    /// verifier takes.
    ///
    /// [`takes`]: Self::takes
    #[must_use]
    pub fn takes_from(&self, fewest_bits: usize) -> bool {
        match &self.0 {
            Public::Rsa { modulus, exponent } => {
                // A number longer than eight bytes overflows, and is past the
                // largest exponent.
                let value = exponent.iter().try_fold(0_u64, |value, byte| {
                    value
                        .checked_mul(256)
                        .and_then(|value| value.checked_add(u64::from(*byte)))
                });
                (fewest_bits..=MOST_RSA_BITS).contains(&self.bits())
                    && modulus.last().is_some_and(|last| last & 1 == 1)
                    && value.is_some_and(|value| {
                        value & 1 == 1 && value > 1 && value <= LARGEST_EXPONENT
                    })
            }
            Public::Ed25519(_) | Public::Ec { .. } | Public::MlDsa { .. } => true,
        }
    }

    /// The key on `curve` whose point is `point`, with both of its
    /// coordinates.
    ///
    /// Whether the point is on the curve is for the implementation that
    /// checks a signature with it to judge, as every one of them does.
    ///
    /// # Errors
    ///
    /// Where the point is written with one coordinate, which is not read
    /// here, or is not as long as a point on the curve.
    pub fn ec(curve: Curve, point: &[u8]) -> Result<Self, KeyError> {
        let length = curve.length();
        match point {
            [UNCOMPRESSED, coordinates @ ..] if coordinates.len() == length.saturating_mul(2) => {
                Ok(Self(Public::Ec {
                    curve,
                    point: point.to_vec(),
                }))
            }
            [0x02 | 0x03, coordinate @ ..] if coordinate.len() == length => {
                Err(Reason::Unsupported.into())
            }
            _ => Err(Reason::Invalid.into()),
        }
    }

    /// The key of the kind `kind` whose bytes are `raw`, in the form a key
    /// of the kind is carried in where nothing around it names its type,
    /// as a peer hands one over beside the kind it says, and as a JWK's or
    /// a COSE key's members hold it: an Ed25519 key's 32 bytes, an EC key's
    /// point with both of its coordinates, an RSA key's PKCS#1
    /// `RSAPublicKey`, and an ML-DSA key as FIPS 204 encodes it. Each is read
    /// as [`PublicKey::ed25519`], [`PublicKey::ec`], [`PublicKey::from_pkcs1`]
    /// and [`PublicKey::ml_dsa`] read it.
    ///
    /// # Errors
    ///
    /// As each of those refuses the bytes, and [`Reason::Unsupported`] for a
    /// shared secret, which is no public key:
    /// [`SharedKey::new`](crate::SharedKey::new) holds one.
    pub fn raw(kind: KeyKind, raw: &[u8]) -> Result<Self, KeyError> {
        match kind {
            KeyKind::Shared => Err(Reason::Unsupported.into()),
            KeyKind::Rsa => Self::from_pkcs1(raw),
            KeyKind::Ec(curve) => Self::ec(curve, raw),
            KeyKind::Ed25519 => Self::ed25519(raw),
            KeyKind::MlDsa44 | KeyKind::MlDsa65 | KeyKind::MlDsa87 => Self::ml_dsa(kind, raw),
        }
    }

    /// The key a DER `SubjectPublicKeyInfo` holds (RFC 5280, section
    /// 4.1.2.7): what `openssl pkey -pubout` writes, and what an `ActivityPub`
    /// actor publishes.
    ///
    /// # Errors
    ///
    /// Where `der` is not one, or holds a key of another algorithm or curve
    /// than these.
    pub fn from_spki(der: &[u8]) -> Result<Self, KeyError> {
        if der.len() > MOST_KEY_BYTES {
            return Err(Reason::TooLarge.into());
        }
        let encoding = || KeyError::new(Reason::Encoding);
        let mut info = Reader::new(der::whole(der, SEQUENCE).ok_or_else(encoding)?);
        let mut algorithm = Reader::new(info.element(SEQUENCE).ok_or_else(encoding)?);
        let key = info
            .element(BIT_STRING)
            .and_then(der::bits)
            .ok_or_else(encoding)?;
        info.end().ok_or_else(encoding)?;
        match algorithm.element(OID).ok_or_else(encoding)? {
            der::RSA_ENCRYPTION => {
                // RFC 3279 writes the parameters as NULL; some writers
                // leave them out, and either is the same key.
                let parameters = algorithm.optional(NULL);
                algorithm.end().ok_or_else(encoding)?;
                if parameters.is_some_and(|content| !content.is_empty()) {
                    return Err(encoding());
                }
                Self::from_pkcs1(key)
            }
            der::EC_PUBLIC_KEY => {
                let curve = algorithm.element(OID).ok_or_else(encoding)?;
                algorithm.end().ok_or_else(encoding)?;
                Self::ec(curve_of(curve)?, key)
            }
            der::ED25519 => {
                algorithm.end().ok_or_else(encoding)?;
                Self::ed25519(key)
            }
            other => {
                let kind = ml_dsa_of(other).ok_or(Reason::Unsupported)?;
                // RFC 9881 writes no parameters.
                algorithm.end().ok_or_else(encoding)?;
                Self::ml_dsa(kind, key)
            }
        }
    }

    /// The RSA key a DER PKCS#1 `RSAPublicKey` holds (RFC 8017, appendix
    /// A.1.1).
    ///
    /// # Errors
    ///
    /// Where `der` is not one, or its numbers cannot be a key's.
    pub fn from_pkcs1(der: &[u8]) -> Result<Self, KeyError> {
        if der.len() > MOST_KEY_BYTES {
            return Err(Reason::TooLarge.into());
        }
        let encoding = || KeyError::new(Reason::Encoding);
        let mut numbers = Reader::new(der::whole(der, SEQUENCE).ok_or_else(encoding)?);
        let modulus = numbers.unsigned().ok_or_else(encoding)?;
        let exponent = numbers.unsigned().ok_or_else(encoding)?;
        numbers.end().ok_or_else(encoding)?;
        Self::rsa(modulus, exponent)
    }

    /// The key the one PEM block `text` holds: a `PUBLIC KEY`, which is a
    /// `SubjectPublicKeyInfo`, or an `RSA PUBLIC KEY`, which is PKCS#1.
    ///
    /// # Errors
    ///
    /// Where `text` is not one such block, or what it holds cannot be read
    /// as [`PublicKey::from_spki`] and [`PublicKey::from_pkcs1`] read it.
    pub fn from_pem(text: &str) -> Result<Self, KeyError> {
        if text.len() > MOST_TEXT_BYTES {
            return Err(Reason::TooLarge.into());
        }
        match pem::unarmour_held(text) {
            Some((pem::PUBLIC_KEY, der)) => Self::from_spki(&der),
            Some((pem::RSA_PUBLIC_KEY, der)) => Self::from_pkcs1(&der),
            _ => Err(Reason::Armour.into()),
        }
    }

    /// The kind of the key.
    #[must_use]
    pub const fn kind(&self) -> KeyKind {
        match &self.0 {
            Public::Ed25519(_) => KeyKind::Ed25519,
            Public::Rsa { .. } => KeyKind::Rsa,
            Public::Ec { curve, .. } => KeyKind::Ec(*curve),
            Public::MlDsa { kind, .. } => *kind,
        }
    }

    /// How many bits the key has: an RSA key's modulus, counted from its
    /// first bit that is set, or the size of its curve.
    #[must_use]
    pub fn bits(&self) -> usize {
        match &self.0 {
            Public::Ed25519(_) => 256,
            Public::Rsa { modulus, .. } => modulus.first().map_or(0, |first| {
                modulus
                    .len()
                    .saturating_mul(8)
                    .saturating_sub(usize::try_from(first.leading_zeros()).unwrap_or_default())
            }),
            Public::Ec { curve, .. } => curve.length().saturating_mul(8),
            // The size OpenSSL gives an ML-DSA key: its bytes, as bits.
            Public::MlDsa { key, .. } => key.len().saturating_mul(8),
        }
    }

    /// The numbers the key is.
    #[must_use]
    pub fn material(&self) -> Material<'_> {
        match &self.0 {
            Public::Ed25519(key) => Material::Ed25519(key),
            Public::Rsa { modulus, exponent } => Material::Rsa { modulus, exponent },
            Public::Ec { curve, point } => Material::Ec {
                curve: *curve,
                point,
            },
            Public::MlDsa { kind, key } => Material::MlDsa { kind: *kind, key },
        }
    }

    /// The key as a DER `SubjectPublicKeyInfo`.
    #[must_use]
    pub fn to_spki(&self) -> Vec<u8> {
        let (algorithm, key) = match &self.0 {
            Public::Ed25519(key) => (der::write(SEQUENCE, &[&oid(der::ED25519)]), key.to_vec()),
            Public::Rsa { .. } => (
                der::write(SEQUENCE, &[&oid(der::RSA_ENCRYPTION), &der::NULL_ELEMENT]),
                self.to_pkcs1().unwrap_or_default(),
            ),
            Public::Ec { curve, point } => (
                der::write(
                    SEQUENCE,
                    &[&oid(der::EC_PUBLIC_KEY), &oid(curve_oid(*curve))],
                ),
                point.clone(),
            ),
            Public::MlDsa { kind, key } => (
                der::write(SEQUENCE, &[&oid(ml_dsa_oid(*kind))]),
                key.clone(),
            ),
        };
        let key = der::write(BIT_STRING, &[&[0], &key]);
        der::write(SEQUENCE, &[&algorithm, &key])
    }

    /// An RSA key as a DER PKCS#1 `RSAPublicKey`, and nothing for a key of
    /// another kind, which has no such form.
    #[must_use]
    pub fn to_pkcs1(&self) -> Option<Vec<u8>> {
        match &self.0 {
            Public::Rsa { modulus, exponent } => {
                let modulus = der::integer(modulus);
                let exponent = der::integer(exponent);
                Some(der::write(SEQUENCE, &[&modulus, &exponent]))
            }
            Public::Ed25519(_) | Public::Ec { .. } | Public::MlDsa { .. } => None,
        }
    }

    /// The key as a `PUBLIC KEY` PEM block, its `SubjectPublicKeyInfo` in
    /// lines of 64 characters.
    #[must_use]
    pub fn to_pem(&self) -> String {
        std::mem::take(&mut *pem::armour_held(&self.to_spki(), pem::PUBLIC_KEY))
    }

    /// The key as a JWK with the members its type requires and no other, in
    /// the order of their names and with no whitespace, and nothing for an
    /// ML-DSA key, which JWS gives no form.
    ///
    /// That is the text RFC 7638 hashes for the key's thumbprint, so the
    /// SHA-256 of this text, in base64url, is the key's JWK thumbprint, the
    /// same however the key was written. A `kid`, `alg` or `use` is the
    /// caller's to add.
    #[must_use]
    pub fn to_jwk(&self) -> Option<String> {
        let members = self.jwk_members()?;
        let written: Vec<String> = members
            .iter()
            .map(|(name, value)| format!(r#""{name}":"{value}""#))
            .collect();
        Some(format!("{{{}}}", written.join(",")))
    }

    /// The members of the key's JWK that its type requires, each by its
    /// name and its value, in the order of their names, and nothing for an
    /// ML-DSA key. No value needs escaping in JSON: each is base64url or
    /// the name of a curve or a type.
    pub(crate) fn jwk_members(&self) -> Option<Vec<(&'static str, String)>> {
        match &self.0 {
            Public::Ed25519(key) => Some(vec![
                ("crv", "Ed25519".to_owned()),
                ("kty", "OKP".to_owned()),
                ("x", encode_base64url(key)),
            ]),
            Public::Rsa { modulus, exponent } => Some(vec![
                ("e", encode_base64url(exponent)),
                ("kty", "RSA".to_owned()),
                ("n", encode_base64url(modulus)),
            ]),
            Public::Ec { curve, point } => {
                let (x, y) = point
                    .get(1..)
                    .and_then(|coordinates| coordinates.split_at_checked(curve.length()))
                    .unwrap_or_default();
                Some(vec![
                    ("crv", curve.jwk().to_owned()),
                    ("kty", "EC".to_owned()),
                    ("x", encode_base64url(x)),
                    ("y", encode_base64url(y)),
                ])
            }
            Public::MlDsa { .. } => None,
        }
    }
}

/// Shows the kind of the key and its size, which is what tells two keys
/// apart in a log; its numbers are the key's to publish and say nothing to
/// a reader.
impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PublicKey")
            .field("kind", &self.kind())
            .field("bits", &self.bits())
            .finish()
    }
}

/// `bytes` without its leading zero bytes.
pub(crate) fn significant(bytes: &[u8]) -> &[u8] {
    let start = bytes.iter().take_while(|byte| **byte == 0).count();
    bytes.get(start..).unwrap_or_default()
}

/// The curve the content of an object identifier names.
pub(crate) fn curve_of(oid: &[u8]) -> Result<Curve, KeyError> {
    match oid {
        der::P256 => Ok(Curve::P256),
        der::P384 => Ok(Curve::P384),
        _ => Err(Reason::Unsupported.into()),
    }
}

/// The content of the object identifier of `curve`.
pub(crate) const fn curve_oid(curve: Curve) -> &'static [u8] {
    match curve {
        Curve::P256 => der::P256,
        Curve::P384 => der::P384,
    }
}

/// The bytes of a public key of the ML-DSA parameter set `kind`, and
/// nothing for a kind that is not one.
pub(crate) const fn ml_dsa_length(kind: KeyKind) -> Option<usize> {
    match kind {
        KeyKind::MlDsa44 => Some(ML_DSA_44_LENGTH),
        KeyKind::MlDsa65 => Some(ML_DSA_65_LENGTH),
        KeyKind::MlDsa87 => Some(ML_DSA_87_LENGTH),
        KeyKind::Shared | KeyKind::Rsa | KeyKind::Ec(_) | KeyKind::Ed25519 => None,
    }
}

/// The ML-DSA parameter set the content of an object identifier names.
fn ml_dsa_of(oid: &[u8]) -> Option<KeyKind> {
    match oid {
        der::ML_DSA_44 => Some(KeyKind::MlDsa44),
        der::ML_DSA_65 => Some(KeyKind::MlDsa65),
        der::ML_DSA_87 => Some(KeyKind::MlDsa87),
        _ => None,
    }
}

/// The content of the object identifier of the ML-DSA parameter set
/// `kind`; that of ML-DSA-87 for any other, which no key of it is.
const fn ml_dsa_oid(kind: KeyKind) -> &'static [u8] {
    match kind {
        KeyKind::MlDsa44 => der::ML_DSA_44,
        KeyKind::MlDsa65 => der::ML_DSA_65,
        _ => der::ML_DSA_87,
    }
}

/// The object identifier whose content is `content`, as DER.
pub(crate) fn oid(content: &[u8]) -> Vec<u8> {
    der::write(OID, &[content])
}

#[cfg(test)]
mod tests;

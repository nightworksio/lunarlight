//! The keys that are credentials: a private key, and a secret both sides
//! hold.

use std::fmt;

use lunarlight_secret::Secret;
use zeroize::Zeroizing;

use crate::algorithm::{Algorithm, Curve, KeyKind};
use crate::der::{
    self, BIT_STRING, CONTEXT_0, CONTEXT_1, IMPLICIT_1, NULL, OCTET_STRING, OID, Reader, SEQUENCE,
};
use crate::error::{CryptoError, KeyError, Reason};
use crate::pem;
use crate::public::{
    MOST_KEY_BYTES, MOST_RSA_BYTES, MOST_TEXT_BYTES, PublicKey, curve_of, curve_oid, oid,
};

/// The bytes of an Ed25519 private key, its seed.
pub const ED25519_SEED_LENGTH: usize = 32;

/// The DER of a PKCS#8 version 0, which is every key's but one that carries
/// its public key beside it.
const VERSION_0: [u8; 3] = [0x02, 1, 0];
/// The DER of version 1 of an EC private key, the only one there is.
const EC_VERSION: [u8; 3] = [0x02, 1, 1];

/// A private key, which signs.
///
/// It is held as PKCS#8 DER (RFC 5958), the one form every library reads a
/// key of each kind from, in a [`Secret`]: its `Debug` and `Display` show
/// its kind and the secret's name and never its bytes, and the bytes are
/// zeroed when it is dropped. An RSA key written as PKCS#1, and a key read
/// from a JWK, are written into PKCS#8 as they are read, so whatever signs
/// with it reads one form.
#[derive(Clone)]
pub struct PrivateKey {
    kind: KeyKind,
    der: Secret<Vec<u8>>,
}

impl PrivateKey {
    /// The key the one PEM block in `text` holds: a `PRIVATE KEY`, which is
    /// PKCS#8, an `RSA PRIVATE KEY`, which is PKCS#1, or an `EC PRIVATE
    /// KEY`, which is SEC1. It is named after the secret.
    ///
    /// An encrypted key is refused: its block has headers, or is an
    /// `ENCRYPTED PRIVATE KEY`, and the password is the caller's to apply.
    ///
    /// # Errors
    ///
    /// Where `text` is not one such block, or what it holds cannot be read
    /// as [`PrivateKey::from_pkcs8`], [`PrivateKey::from_pkcs1`] and
    /// [`PrivateKey::from_sec1`] read it.
    pub fn from_pem(text: &Secret<String>) -> Result<Self, KeyError> {
        let name = text.name();
        let read = || {
            if text.expose().len() > MOST_TEXT_BYTES {
                return Err(Reason::TooLarge.into());
            }
            match pem::unarmour_held(text.expose()) {
                Some((pem::PRIVATE_KEY, der)) => Self::pkcs8(der, name),
                Some((pem::RSA_PRIVATE_KEY, der)) => Self::pkcs1(&der, name),
                Some((pem::EC_PRIVATE_KEY, der)) => Self::sec1(&der, name),
                _ => Err(KeyError::new(Reason::Armour)),
            }
        };
        read().map_err(|error| error.named(name))
    }

    /// The key a DER PKCS#8 `PrivateKeyInfo` or `OneAsymmetricKey` holds
    /// (RFC 5958): an RSA key, an EC key on P-256 or P-384, or an Ed25519
    /// key (RFC 8410). `der` is kept as it is handed over, the form every
    /// key is held in, so no copy of the key is made.
    ///
    /// # Errors
    ///
    /// Where `der` is not one, or holds a key of another algorithm or curve.
    pub fn from_pkcs8(der: Secret<Vec<u8>>) -> Result<Self, KeyError> {
        let name = der.name().map(str::to_owned);
        let kind = kind_of(der.expose()).map_err(|error| error.named(name.as_deref()))?;
        Ok(Self { kind, der })
    }

    /// The RSA key a DER PKCS#1 `RSAPrivateKey` holds (RFC 8017, appendix
    /// A.1.2), which is how some services hand out a key they made.
    ///
    /// # Errors
    ///
    /// Where `der` is not one with two primes.
    pub fn from_pkcs1(der: &Secret<Vec<u8>>) -> Result<Self, KeyError> {
        Self::pkcs1(der.expose(), der.name()).map_err(|error| error.named(der.name()))
    }

    /// The elliptic curve key a DER SEC1 `ECPrivateKey` holds (RFC 5915),
    /// on P-256 or P-384, which is how OpenSSL writes a key it makes with
    /// `ecparam`.
    ///
    /// The structure has to name its curve: outside PKCS#8 nothing else
    /// says which one the key is on, and RFC 5915 has every writer name it.
    ///
    /// # Errors
    ///
    /// Where `der` is not one, names no curve, or names another than these.
    pub fn from_sec1(der: &Secret<Vec<u8>>) -> Result<Self, KeyError> {
        Self::sec1(der.expose(), der.name()).map_err(|error| error.named(der.name()))
    }

    /// The elliptic curve key on `curve` whose private value is `private`,
    /// big-endian at the curve's length, and whose public point is `point`,
    /// uncompressed, written into PKCS#8 as OpenSSL writes one: RFC 5915's
    /// structure with the point and without the curve, which PKCS#8 names
    /// around it. It is named after the secret.
    ///
    /// It is how a key worked out from its scalar is held, as a key drawn
    /// from random bytes is. The point is read as [`PublicKey::ec`] reads
    /// one, and is not held to the private value here: as with a key read
    /// from PKCS#8, the implementation that signs with it refuses one whose
    /// point is not its own.
    ///
    /// # Errors
    ///
    /// Where `point` is not a point of the curve's length, as
    /// [`PublicKey::ec`] refuses it, and then [`Reason::Invalid`] where
    /// `private` is not as long as the curve's private values.
    pub fn from_ec(
        curve: Curve,
        private: &Secret<Vec<u8>>,
        point: &[u8],
    ) -> Result<Self, KeyError> {
        let name = private.name();
        Self::ec(curve, private.expose(), point, name).map_err(|error| error.named(name))
    }

    /// The Ed25519 key whose seed is `seed`, written into PKCS#8 as RFC 8410
    /// and OpenSSL write one: the seed alone, which the public key is
    /// worked out from. It is named after the secret.
    ///
    /// # Errors
    ///
    /// [`Reason::Invalid`] where `seed` is not [`ED25519_SEED_LENGTH`]
    /// bytes.
    pub fn from_ed25519(seed: &Secret<Vec<u8>>) -> Result<Self, KeyError> {
        let name = seed.name();
        Self::ed25519(seed.expose(), name).map_err(|error| error.named(name))
    }

    /// The key PKCS#8 `der` holds, named `name`.
    fn pkcs8(mut der: Zeroizing<Vec<u8>>, name: Option<&str>) -> Result<Self, KeyError> {
        let kind = kind_of(&der)?;
        Ok(Self {
            kind,
            der: Secret::named_if(name, std::mem::take(&mut *der)),
        })
    }

    /// The RSA key PKCS#1 `der` holds, named `name`, written into PKCS#8.
    fn pkcs1(der: &[u8], name: Option<&str>) -> Result<Self, KeyError> {
        rsa(der)?;
        Self::pkcs8(wrap(&rsa_algorithm(), der), name)
    }

    /// The key SEC1 `der` holds, named `name`, written into PKCS#8 on the
    /// curve it names. The structure goes in as it is, its curve still named
    /// inside, and is read through there as any PKCS#8 key is.
    fn sec1(der: &[u8], name: Option<&str>) -> Result<Self, KeyError> {
        let algorithm = der::write_held(
            SEQUENCE,
            &[&oid(der::EC_PUBLIC_KEY), &oid(curve_oid(named_curve(der)?))],
        );
        Self::pkcs8(wrap(&algorithm, der), name)
    }

    /// The RSA key of the big-endian numbers of a PKCS#1 key, in its order:
    /// the modulus, the public and private exponents, the two primes, the
    /// exponents modulo each prime less one, and the inverse of the second
    /// prime modulo the first.
    pub(crate) fn rsa_numbers(numbers: &[&[u8]; 8], name: Option<&str>) -> Result<Self, KeyError> {
        let integers: Vec<Zeroizing<Vec<u8>>> = numbers
            .iter()
            .map(|number| der::integer_held(number))
            .collect();
        let mut parts: Vec<&[u8]> = vec![VERSION_0.as_slice()];
        parts.extend(integers.iter().map(|integer| integer.as_slice()));
        Self::pkcs1(&der::write_held(SEQUENCE, &parts), name)
    }

    /// The key on `curve` whose private value is `private` and whose public
    /// point is `point`, written as RFC 5915 writes it, in PKCS#8.
    pub(crate) fn ec(
        curve: Curve,
        private: &[u8],
        point: &[u8],
        name: Option<&str>,
    ) -> Result<Self, KeyError> {
        let public = der::write_held(BIT_STRING, &[&[0], point]);
        let key = der::write_held(
            SEQUENCE,
            &[
                &EC_VERSION,
                &der::write_held(OCTET_STRING, &[private]),
                &der::write_held(CONTEXT_1, &[&public]),
            ],
        );
        let algorithm = der::write_held(
            SEQUENCE,
            &[&oid(der::EC_PUBLIC_KEY), &oid(curve_oid(curve))],
        );
        Self::pkcs8(wrap(&algorithm, &key), name)
    }

    /// The Ed25519 key whose seed is `seed`, written as RFC 8410 writes it.
    pub(crate) fn ed25519(seed: &[u8], name: Option<&str>) -> Result<Self, KeyError> {
        let key = der::write_held(OCTET_STRING, &[seed]);
        let algorithm = der::write_held(SEQUENCE, &[&oid(der::ED25519)]);
        Self::pkcs8(wrap(&algorithm, &key), name)
    }

    /// The kind of the key.
    #[must_use]
    pub const fn kind(&self) -> KeyKind {
        self.kind
    }

    /// The name of the secret the key was read from, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.der.name()
    }

    /// The key as PKCS#8 DER, still a secret: whatever reads the bytes says
    /// so by calling [`Secret::expose`].
    #[must_use]
    pub const fn pkcs8_der(&self) -> &Secret<Vec<u8>> {
        &self.der
    }

    /// The public point an elliptic curve key carries beside its private
    /// value, as RFC 5915 writes it in the key's own structure: what
    /// OpenSSL, Web Crypto and a JWK read here all write. Nothing for a key
    /// of another kind, or one written without it.
    pub(crate) fn ec_point(&self) -> Option<Vec<u8>> {
        let mut info = Reader::new(der::whole(self.der.expose(), SEQUENCE)?);
        info.version()?;
        let mut algorithm = Reader::new(info.element(SEQUENCE)?);
        if algorithm.element(OID)? != der::EC_PUBLIC_KEY {
            return None;
        }
        let mut key = Reader::new(der::whole(info.element(OCTET_STRING)?, SEQUENCE)?);
        key.version()?;
        key.element(OCTET_STRING)?;
        key.optional(CONTEXT_0);
        let public = key.optional(CONTEXT_1)?;
        der::whole(public, BIT_STRING)
            .and_then(der::bits)
            .map(<[u8]>::to_vec)
    }

    /// The public key the key carries beside its private value, as it is
    /// written: an RSA key's modulus and public exponent, which PKCS#1
    /// always writes; an elliptic curve key's point, where RFC 5915's
    /// structure has it; and an Ed25519 key's public key, where RFC 5958's
    /// version 1 carries it, tagged either way it may be. Nothing where the
    /// key carries none.
    ///
    /// It is what the key says of itself, and is not held to the private
    /// value here: an implementation that can work the public half out
    /// without the private value leaving it, such as one whose key the host
    /// keeps, reads it here, and checks a signature it makes against it.
    #[must_use]
    pub fn carried(&self) -> Option<PublicKey> {
        match self.kind {
            KeyKind::Rsa => {
                let mut info = Reader::new(der::whole(self.der.expose(), SEQUENCE)?);
                info.version()?;
                info.element(SEQUENCE)?;
                let key = info.element(OCTET_STRING)?;
                let mut numbers = Reader::new(der::whole(key, SEQUENCE)?);
                numbers.version()?;
                PublicKey::rsa(numbers.unsigned()?, numbers.unsigned()?).ok()
            }
            KeyKind::Ec(curve) => PublicKey::ec(curve, &self.ec_point()?).ok(),
            KeyKind::Ed25519 => {
                let mut info = Reader::new(der::whole(self.der.expose(), SEQUENCE)?);
                info.version()?;
                info.element(SEQUENCE)?;
                info.element(OCTET_STRING)?;
                info.optional(CONTEXT_0);
                let content = match info.optional(CONTEXT_1) {
                    Some(wrapped) => der::whole(wrapped, BIT_STRING)?,
                    None => info.optional(IMPLICIT_1)?,
                };
                PublicKey::ed25519(der::bits(content)?).ok()
            }
            _ => None,
        }
    }

    /// The key as a `PRIVATE KEY` PEM block, a secret named as the key is.
    #[must_use]
    pub fn to_pem(&self) -> Secret<String> {
        pem::armour_private(&self.der)
    }
}

/// Shows the kind of the key and the secret's name, never its bytes.
impl fmt::Debug for PrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrivateKey")
            .field("kind", &self.kind)
            .field("der", &self.der)
            .finish()
    }
}

/// The redaction, as the secret's own `Display` writes it.
impl fmt::Display for PrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.der, f)
    }
}

/// A secret both sides hold: what an HMAC is keyed with, and what a value
/// is sealed under.
#[derive(Clone)]
pub struct SharedKey(Secret<Vec<u8>>);

impl SharedKey {
    /// The key whose bytes are `secret`'s. The secret is kept as it is
    /// handed over, so no copy of the key is made.
    ///
    /// # Errors
    ///
    /// Where the secret is empty: an HMAC under no key is one anybody can
    /// make.
    pub fn new(secret: Secret<Vec<u8>>) -> Result<Self, KeyError> {
        if secret.expose().is_empty() {
            return Err(KeyError::new(Reason::Invalid).named(secret.name()));
        }
        Ok(Self(secret))
    }

    /// The key whose bytes are those of the text `secret` holds, as a
    /// webhook's signing secret is written. It is named after the secret.
    ///
    /// # Errors
    ///
    /// Where the text is empty.
    pub fn from_text(secret: &Secret<String>) -> Result<Self, KeyError> {
        Self::new(Secret::named_if(
            secret.name(),
            secret.expose().as_bytes().to_vec(),
        ))
    }

    /// The name of the secret the key was read from, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.0.name()
    }

    /// The key's bytes, still a secret.
    #[must_use]
    pub const fn secret(&self) -> &Secret<Vec<u8>> {
        &self.0
    }
}

/// Shows the secret's name, never its bytes.
impl fmt::Debug for SharedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SharedKey").field(&self.0).finish()
    }
}

/// The redaction, as the secret's own `Display` writes it.
impl fmt::Display for SharedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// A key a signature is made with: a shared secret for an HMAC, or a
/// private key.
#[derive(Debug, Clone, Copy)]
pub enum SigningKey<'a> {
    /// A secret both sides hold.
    Shared(&'a SharedKey),
    /// A private key.
    Private(&'a PrivateKey),
}

impl SigningKey<'_> {
    /// The key, where it is of the kind `algorithm` takes.
    ///
    /// # Errors
    ///
    /// [`CryptoError::WrongKey`] where it is not.
    pub fn fitting(self, algorithm: Algorithm) -> Result<Self, CryptoError> {
        if algorithm.fits(self.kind()) {
            Ok(self)
        } else {
            Err(CryptoError::WrongKey {
                algorithm,
                name: self.name().map(str::to_owned),
            })
        }
    }

    /// The kind of the key.
    #[must_use]
    pub const fn kind(self) -> KeyKind {
        match self {
            Self::Shared(_) => KeyKind::Shared,
            Self::Private(key) => key.kind(),
        }
    }

    /// The name of the secret the key was read from, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Shared(key) => key.name(),
            Self::Private(key) => key.name(),
        }
    }
}

impl<'a> From<&'a SharedKey> for SigningKey<'a> {
    fn from(key: &'a SharedKey) -> Self {
        Self::Shared(key)
    }
}

impl<'a> From<&'a PrivateKey> for SigningKey<'a> {
    fn from(key: &'a PrivateKey) -> Self {
        Self::Private(key)
    }
}

/// A key a signature is checked with: a shared secret for an HMAC, or a
/// public key.
#[derive(Debug, Clone, Copy)]
pub enum VerifyingKey<'a> {
    /// A secret both sides hold.
    Shared(&'a SharedKey),
    /// A public key.
    Public(&'a PublicKey),
}

impl VerifyingKey<'_> {
    /// The key, where it is of the kind `algorithm` takes.
    ///
    /// # Errors
    ///
    /// [`CryptoError::WrongKey`] where it is not.
    pub fn fitting(self, algorithm: Algorithm) -> Result<Self, CryptoError> {
        if algorithm.fits(self.kind()) {
            Ok(self)
        } else {
            Err(CryptoError::WrongKey {
                algorithm,
                name: self.name().map(str::to_owned),
            })
        }
    }

    /// The kind of the key.
    #[must_use]
    pub const fn kind(self) -> KeyKind {
        match self {
            Self::Shared(_) => KeyKind::Shared,
            Self::Public(key) => key.kind(),
        }
    }

    /// The name of the secret the key was read from, where it has one: a
    /// public key has none.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Shared(key) => key.name(),
            Self::Public(_) => None,
        }
    }
}

impl<'a> From<&'a SharedKey> for VerifyingKey<'a> {
    fn from(key: &'a SharedKey) -> Self {
        Self::Shared(key)
    }
}

impl<'a> From<&'a PublicKey> for VerifyingKey<'a> {
    fn from(key: &'a PublicKey) -> Self {
        Self::Public(key)
    }
}

/// The `AlgorithmIdentifier` of an RSA key.
fn rsa_algorithm() -> Zeroizing<Vec<u8>> {
    der::write_held(SEQUENCE, &[&oid(der::RSA_ENCRYPTION), &der::NULL_ELEMENT])
}

/// The PKCS#8 key of `algorithm` whose own structure is `key`, written into
/// one buffer of its size: the structure is copied once, into a buffer that
/// is zeroed when it is dropped.
fn wrap(algorithm: &[u8], key: &[u8]) -> Zeroizing<Vec<u8>> {
    der::write_held(
        SEQUENCE,
        &[
            &VERSION_0,
            algorithm,
            &der::header(OCTET_STRING, key.len()),
            key,
        ],
    )
}

/// The kind of the key the PKCS#8 `der` holds, once its structure, and that
/// of the key inside it, are read through.
fn kind_of(der: &[u8]) -> Result<KeyKind, KeyError> {
    if der.len() > MOST_KEY_BYTES {
        return Err(Reason::TooLarge.into());
    }
    let encoding = || KeyError::new(Reason::Encoding);
    let mut info = Reader::new(der::whole(der, SEQUENCE).ok_or_else(encoding)?);
    let version = info.version().ok_or_else(encoding)?;
    let mut algorithm = Reader::new(info.element(SEQUENCE).ok_or_else(encoding)?);
    let key = info.element(OCTET_STRING).ok_or_else(encoding)?;
    // The attributes say nothing a signature needs, and are passed over.
    info.optional(CONTEXT_0);
    // Version 1 may carry the public key, which RFC 5958 tags `[1]` in
    // place of a `BIT STRING`, and some writers wrap in `[1]` instead. The
    // implementation that signs is the one to check it against the private
    // key, so here it is passed over too.
    match version {
        0 => {}
        1 => {
            info.optional(CONTEXT_1)
                .or_else(|| info.optional(IMPLICIT_1));
        }
        _ => return Err(encoding()),
    }
    info.end().ok_or_else(encoding)?;
    match algorithm.element(OID).ok_or_else(encoding)? {
        der::RSA_ENCRYPTION => {
            let parameters = algorithm.optional(NULL);
            algorithm.end().ok_or_else(encoding)?;
            if parameters.is_some_and(|content| !content.is_empty()) {
                return Err(encoding());
            }
            rsa(key)?;
            Ok(KeyKind::Rsa)
        }
        der::EC_PUBLIC_KEY => {
            let curve = curve_of(algorithm.element(OID).ok_or_else(encoding)?)?;
            algorithm.end().ok_or_else(encoding)?;
            ec(key, curve)?;
            Ok(KeyKind::Ec(curve))
        }
        der::ED25519 => {
            algorithm.end().ok_or_else(encoding)?;
            let seed = der::whole(key, OCTET_STRING).ok_or_else(encoding)?;
            if seed.len() != ED25519_SEED_LENGTH {
                return Err(Reason::Invalid.into());
            }
            Ok(KeyKind::Ed25519)
        }
        _ => Err(Reason::Unsupported.into()),
    }
}

/// Reads PKCS#1 `der` through: a version 0 key of two primes and its eight
/// numbers. A key of more primes, version 1, is refused as one that is not
/// read here.
fn rsa(der: &[u8]) -> Result<(), KeyError> {
    if der.len() > MOST_KEY_BYTES {
        return Err(Reason::TooLarge.into());
    }
    let encoding = || KeyError::new(Reason::Encoding);
    let mut numbers = Reader::new(der::whole(der, SEQUENCE).ok_or_else(encoding)?);
    match numbers.version().ok_or_else(encoding)? {
        0 => {}
        1 => return Err(Reason::Unsupported.into()),
        _ => return Err(encoding()),
    }
    let modulus = numbers.unsigned().ok_or_else(encoding)?;
    let exponent = numbers.unsigned().ok_or_else(encoding)?;
    for _ in 0..6 {
        numbers.unsigned().ok_or_else(encoding)?;
    }
    numbers.end().ok_or_else(encoding)?;
    if modulus.len() > MOST_RSA_BYTES {
        return Err(Reason::TooLarge.into());
    }
    PublicKey::rsa(modulus, exponent).map(drop)
}

/// The curve the RFC 5915 `ECPrivateKey` `der` names in its parameters,
/// which follow its version and its private value. One that names none
/// cannot be placed on a curve, and is refused as not written the way the
/// RFC has it written.
fn named_curve(der: &[u8]) -> Result<Curve, KeyError> {
    let encoding = || KeyError::new(Reason::Encoding);
    let mut key = Reader::new(der::whole(der, SEQUENCE).ok_or_else(encoding)?);
    key.version().ok_or_else(encoding)?;
    key.element(OCTET_STRING).ok_or_else(encoding)?;
    let named = key.optional(CONTEXT_0).ok_or_else(encoding)?;
    curve_of(der::whole(named, OID).ok_or_else(encoding)?)
}

/// Reads the RFC 5915 `ECPrivateKey` `der` on `curve` through: version 1,
/// a private value at the curve's length, the curve again where it is
/// named, and the public point where it is given.
fn ec(der: &[u8], curve: Curve) -> Result<(), KeyError> {
    let encoding = || KeyError::new(Reason::Encoding);
    let mut key = Reader::new(der::whole(der, SEQUENCE).ok_or_else(encoding)?);
    if key.version().ok_or_else(encoding)? != 1 {
        return Err(encoding());
    }
    let private = key.element(OCTET_STRING).ok_or_else(encoding)?;
    if let Some(named) = key.optional(CONTEXT_0) {
        let named = der::whole(named, OID).ok_or_else(encoding)?;
        if curve_of(named)? != curve {
            return Err(Reason::Invalid.into());
        }
    }
    if let Some(public) = key.optional(CONTEXT_1) {
        let point = der::whole(public, BIT_STRING)
            .and_then(der::bits)
            .ok_or_else(encoding)?;
        PublicKey::ec(curve, point)?;
    }
    key.end().ok_or_else(encoding)?;
    if private.len() != curve.length() {
        return Err(Reason::Invalid.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;

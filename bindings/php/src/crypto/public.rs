//! `Lunarlight\Crypto\PublicKey`: what checks a signature, and what is
//! published so that others can, read and written in every form the crate
//! reads and writes it.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_crypto::{
    ED25519_LENGTH, FEWEST_RSA_BITS, ML_DSA_44_LENGTH, ML_DSA_65_LENGTH, ML_DSA_87_LENGTH,
    MOST_KEY_BYTES, MOST_RSA_BITS, MOST_RSA_BYTES, MOST_TEXT_BYTES,
};

use super::{CoseKey, Curve, KeyError, KeyKind};
use crate::number::whole;
use crate::thrown::{made_by_factories, unmade_object};

/// A public key: what checks a signature, and what is published so that
/// others can. It is read from a `SubjectPublicKeyInfo`, an RSA key's
/// PKCS#1, either of those in PEM, the bytes a peer hands over, or a
/// `Jwk`, and written back as each of them. Two keys are equal where they
/// are the same key, however each was written. It is no secret, so a dump
/// shows its kind and its size. What it is read from may be a private key
/// handed by mistake, which is refused, so no trace shows it.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\PublicKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct PublicKey(Option<lunarlight_crypto::PublicKey>);

#[php_impl]
impl PublicKey {
    /// How many bytes an Ed25519 key is.
    #[php(name = "ED25519_LENGTH")]
    const ED25519_LENGTH: usize = ED25519_LENGTH;
    /// How many bytes an ML-DSA-44 key is.
    const ML_DSA_44_LENGTH: usize = ML_DSA_44_LENGTH;
    /// How many bytes an ML-DSA-65 key is.
    const ML_DSA_65_LENGTH: usize = ML_DSA_65_LENGTH;
    /// How many bytes an ML-DSA-87 key is.
    const ML_DSA_87_LENGTH: usize = ML_DSA_87_LENGTH;
    /// The most bytes an RSA modulus is read with.
    const MOST_RSA_BYTES: usize = MOST_RSA_BYTES;
    /// The fewest bits of an RSA modulus a signature is made or checked
    /// with.
    const FEWEST_RSA_BITS: usize = FEWEST_RSA_BITS;
    /// The most bits of an RSA modulus a signature is made or checked
    /// with.
    const MOST_RSA_BITS: usize = MOST_RSA_BITS;
    /// The most bytes of DER a key is read from.
    const MOST_KEY_BYTES: usize = MOST_KEY_BYTES;
    /// The most bytes of text, PEM or JSON, a key is read from.
    const MOST_TEXT_BYTES: usize = MOST_TEXT_BYTES;

    /// The key a DER `SubjectPublicKeyInfo` holds (RFC 5280).
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not one, or holds a key of another
    /// algorithm or curve.
    #[php(sensitive(der))]
    pub fn from_spki(der: BinarySlice<u8>) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PublicKey::from_spki(der.into()))
    }

    /// The RSA key a DER PKCS#1 `RSAPublicKey` holds (RFC 8017).
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not one.
    #[php(sensitive(der))]
    pub fn from_pkcs1(der: BinarySlice<u8>) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PublicKey::from_pkcs1(der.into()))
    }

    /// The key of the one PEM block in `text`: a `PUBLIC KEY`, or an `RSA
    /// PUBLIC KEY`.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not one such block, or what it holds cannot
    /// be read.
    #[php(sensitive(text))]
    pub fn from_pem(text: &str) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PublicKey::from_pem(text))
    }

    /// The key of the `COSE_Key` that `bytes` start with, in CTAP2's
    /// canonical CBOR, with the algorithm its `alg` names and how many
    /// bytes it takes: what follows it is the caller's.
    ///
    /// # Errors
    ///
    /// A `KeyError` past the reader's bounds, where the bytes are no key
    /// read here, or where its algorithm does not fit it.
    #[php(sensitive(bytes))]
    pub fn from_cose(bytes: BinarySlice<u8>) -> Result<CoseKey, PhpException> {
        let read = lunarlight_crypto::PublicKey::from_cose(bytes.into());
        read.map(CoseKey::of).map_err(KeyError::thrown)
    }

    /// The key of `kind` whose bytes a peer hands over as `raw`: Ed25519's
    /// 32 bytes, an EC point with both of its coordinates, RSA's PKCS#1 and
    /// ML-DSA's encoding.
    ///
    /// # Errors
    ///
    /// A `KeyError` where they are not a key of the kind, and of
    /// `Reason::Unsupported` for a shared secret, which is no public key.
    #[php(sensitive(raw))]
    pub fn raw(kind: KeyKind, raw: BinarySlice<u8>) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PublicKey::raw(kind.read(), raw.into()))
    }

    /// The Ed25519 key whose 32 bytes are `key`.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where they are not 32 bytes.
    pub fn ed25519(key: BinarySlice<u8>) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PublicKey::ed25519(key.into()))
    }

    /// The RSA key of the big-endian numbers `modulus` and `exponent`.
    ///
    /// # Errors
    ///
    /// A `KeyError` where the modulus is zero or longer than
    /// `PublicKey::MOST_RSA_BYTES`, or the exponent zero.
    pub fn rsa(modulus: BinarySlice<u8>, exponent: BinarySlice<u8>) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PublicKey::rsa(
            modulus.into(),
            exponent.into(),
        ))
    }

    /// The key on `curve` whose point, with both of its coordinates, is
    /// `point`.
    ///
    /// # Errors
    ///
    /// A `KeyError` where it is not a point of the curve's length, written
    /// uncompressed.
    pub fn ec(curve: Curve, point: BinarySlice<u8>) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PublicKey::ec(curve.read(), point.into()))
    }

    /// The ML-DSA key of `kind` that FIPS 204 encodes as `key`.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Unsupported` where `kind` is not one of
    /// ML-DSA's, and of `Reason::Invalid` where `key` is not as long as a
    /// key of it.
    pub fn ml_dsa(kind: KeyKind, key: BinarySlice<u8>) -> Result<Self, PhpException> {
        read(lunarlight_crypto::PublicKey::ml_dsa(
            kind.read(),
            key.into(),
        ))
    }

    /// The kind of the key.
    ///
    /// # Errors
    ///
    /// An `Error` where the key was not made by the extension, which PHP
    /// never makes of a final class of it.
    pub fn kind(&self) -> Result<KeyKind, PhpException> {
        KeyKind::of(self.key()?.kind())
    }

    /// The size of the key in bits: an RSA modulus's from its first bit
    /// that is set, and a curve's or Ed25519's.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn bits(&self) -> Result<i64, PhpException> {
        Ok(whole(self.key()?.bits()))
    }

    /// Whether a signature is made or checked with the key here: an RSA
    /// key of `PublicKey::FEWEST_RSA_BITS` to `PublicKey::MOST_RSA_BITS`,
    /// odd, with an odd exponent above 1 and at most 2^33 - 1, and every
    /// key of another kind.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn takes(&self) -> Result<bool, PhpException> {
        Ok(self.key()?.takes())
    }

    /// Whether the key is taken as `takes()` says, with an RSA modulus of
    /// `fewest_bits` bits or more in place of `PublicKey::FEWEST_RSA_BITS`:
    /// a rule about key sizes is the caller's, one that has promised to
    /// take what another verifier takes. A count below zero is none.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn takes_from(&self, fewest_bits: i64) -> Result<bool, PhpException> {
        let fewest = usize::try_from(fewest_bits).unwrap_or(0);
        Ok(self.key()?.takes_from(fewest))
    }

    /// Whether `other` is the same key, however each was written.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn equals(&self, other: &PublicKey) -> Result<bool, PhpException> {
        Ok(self.key()? == other.key()?)
    }

    /// The key as a DER `SubjectPublicKeyInfo`.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn to_spki(&self) -> Result<Binary<u8>, PhpException> {
        Ok(Binary::from(self.key()?.to_spki()))
    }

    /// An RSA key as a DER PKCS#1 `RSAPublicKey`, or `null` for a key of
    /// another kind.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn to_pkcs1(&self) -> Result<Option<Binary<u8>>, PhpException> {
        Ok(self.key()?.to_pkcs1().map(Binary::from))
    }

    /// The key as a `PUBLIC KEY` PEM block.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn to_pem(&self) -> Result<String, PhpException> {
        Ok(self.key()?.to_pem())
    }

    /// The key as a JWK of its required members alone, in the order of
    /// their names and with no whitespace, which is the text RFC 7638
    /// hashes for its thumbprint; or `null` for an ML-DSA key, which JWS
    /// names no algorithm of.
    ///
    /// # Errors
    ///
    /// As `kind()`.
    pub fn to_jwk(&self) -> Result<Option<String>, PhpException> {
        Ok(self.key()?.to_jwk())
    }

    /// What a dump shows of it: its kind and its size.
    ///
    /// # Errors
    ///
    /// As `kind()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("kind", self.key()?.kind().name())?;
        shown.insert("bits", whole(self.key()?.bits()))?;
        Ok(shown)
    }
}

impl PublicKey {
    /// The key it holds.
    ///
    /// # Errors
    ///
    /// An `Error` where it holds none, which only an object PHP made with
    /// no constructor does, and PHP makes none of a final class of the
    /// extension.
    pub(crate) fn key(&self) -> Result<&lunarlight_crypto::PublicKey, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }

    /// The object of `key`.
    pub(crate) const fn of(key: lunarlight_crypto::PublicKey) -> Self {
        Self(Some(key))
    }
}

/// The key `read` read, or its refusal, to be thrown.
///
/// # Errors
///
/// The `KeyError` it answers.
fn read(
    read: Result<lunarlight_crypto::PublicKey, lunarlight_crypto::KeyError>,
) -> Result<PublicKey, PhpException> {
    read.map(PublicKey::of).map_err(KeyError::thrown)
}

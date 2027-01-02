//! A public key read from a `COSE_Key` (RFC 9052, section 7), as a passkey's
//! authenticator writes one.
//!
//! What is read is a public key and the one algorithm it is for. The key's
//! `alg` is required, where COSE leaves it out at will: a signature is
//! checked under the algorithm the key names, and never under one the
//! message beside it names. The algorithm has to fit the key, as
//! [`Algorithm::fits`] says, and every coordinate is as long as its curve's:
//! a point is not padded or cut to fit, so one key has one spelling.
//!
//! A point written with one coordinate, its `y` a boolean, is refused as
//! unsupported, as [`PublicKey::ec`] refuses one. A key that carries a
//! private part is refused too: a public key is what is read here, and a
//! private one handed over as public is kept by no one on purpose. A label
//! that is not read is passed over, as COSE lets a key carry more.

use lunarlight_cbor::{Document, Entries, Item, Limits};

use crate::algorithm::{Algorithm, Curve, KeyKind};
use crate::error::{KeyError, Reason};
use crate::public::{ED25519_LENGTH, PublicKey};

/// The label of a key's type.
const KTY: i64 = 1;
/// The label of a key's algorithm.
const ALG: i64 = 3;
/// The labels of the curve, `x` and `y` of an `EC2` key and the curve and
/// `x` of an `OKP` key (RFC 9053, section 7).
const CRV: i64 = -1;
const X: i64 = -2;
const Y: i64 = -3;
/// The label of an `EC2` or `OKP` key's private value.
const D: i64 = -4;
/// The labels of an RSA key's modulus and public exponent (RFC 8230,
/// section 4), and the first and last of its private parts.
const N: i64 = -1;
const E: i64 = -2;
const RSA_PRIVATE: std::ops::RangeInclusive<i64> = -12..=-3;
/// The labels of an `AKP` key's public and private values, as RFC 9964
/// registers them for ML-DSA.
const PUBLIC: i64 = -1;
const PRIVATE: i64 = -2;

/// The key types read here; `AKP`, the key type of ML-DSA, is RFC 9964's.
const OKP: i64 = 1;
const EC2: i64 = 2;
const RSA: i64 = 3;
const AKP: i64 = 7;

/// The curves read here, as COSE numbers them.
const P256: i64 = 1;
const P384: i64 = 2;
const ED25519: i64 = 6;

/// How deep a key is read: a map, and an array in it, its `key_ops`.
const MOST_DEPTH: usize = 2;

/// The most items a key is read with: every label of an RSA private key
/// with each of its values, and room for what is passed over.
const MOST_ITEMS: usize = 64;

/// The bounds a `COSE_Key` is read within, [`PublicKey::from_cose`]'s: a
/// reader that finds where a key ends, or reads one member of it before
/// the key itself, such as an authenticator's data, holds it to the same
/// ones, so that no key is read whole by one and refused by the other.
pub const COSE_KEY_LIMITS: Limits = Limits::new().depth(MOST_DEPTH).items(MOST_ITEMS);

/// A public key read from a `COSE_Key`, with the algorithm it is for and
/// the bytes it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoseKey {
    key: PublicKey,
    algorithm: Algorithm,
    length: usize,
}

impl CoseKey {
    /// The key.
    #[must_use]
    pub const fn key(&self) -> &PublicKey {
        &self.key
    }

    /// The algorithm the key is for, which fits it.
    #[must_use]
    pub const fn algorithm(&self) -> Algorithm {
        self.algorithm
    }

    /// The bytes the key was read from, from the start of what was handed
    /// over: where what follows it begins.
    #[must_use]
    pub const fn length(&self) -> usize {
        self.length
    }

    /// The key, without the rest.
    #[must_use]
    pub fn into_key(self) -> PublicKey {
        self.key
    }
}

impl PublicKey {
    /// The key of the `COSE_Key` that `bytes` start with, in CTAP2's
    /// canonical CBOR, with the algorithm its `alg` names, and how many
    /// bytes it takes: what follows it, such as an authenticator's
    /// extensions, is the caller's.
    ///
    /// The keys read are `EC2` on P-256 and P-384, `OKP` on Ed25519, `RSA`
    /// and `AKP` for ML-DSA, each with an `alg` that fits it. `bytes` are
    /// read within [`COSE_KEY_LIMITS`]: the CBOR reader's own bounds, the
    /// key nested at most two deep and in at most 64 items.
    ///
    /// # Errors
    ///
    /// [`Reason::TooLarge`] past those bounds; [`Reason::Encoding`] where
    /// the bytes are not canonical CBOR, or not a map with a `kty`, an
    /// `alg` and each member its type needs, each of the type it is
    /// written in; [`Reason::Unsupported`] for a type, a curve or an
    /// algorithm that is not read here, or a point written with one
    /// coordinate; and [`Reason::Invalid`] where the algorithm does not fit
    /// the key, a value is not as long as the key's are, or the key
    /// carries a private part.
    pub fn from_cose(bytes: &[u8]) -> Result<CoseKey, KeyError> {
        let document =
            Document::read_prefix(bytes, COSE_KEY_LIMITS).map_err(|error| match error.kind() {
                "too_long" | "depth" | "items" => Reason::TooLarge,
                _ => Reason::Encoding,
            })?;
        let members = document.root().map().ok_or(Reason::Encoding)?;
        let kty = number(&members, KTY)?;
        let algorithm = Algorithm::from_cose(number(&members, ALG)?).ok_or(Reason::Unsupported)?;
        let key = match kty {
            EC2 => ec2(&members)?,
            OKP => okp(&members)?,
            RSA => rsa(&members)?,
            AKP => akp(&members, algorithm)?,
            _ => return Err(Reason::Unsupported.into()),
        };
        if !algorithm.fits(key.kind()) {
            return Err(Reason::Invalid.into());
        }
        Ok(CoseKey {
            key,
            algorithm,
            length: document.length(),
        })
    }
}

/// The integer of the label `label`, which must be there. One that is text
/// names something not registered, which is not read here.
fn number(members: &Entries<'_>, label: i64) -> Result<i64, KeyError> {
    let value = members.integer(label).ok_or(Reason::Encoding)?;
    match value.integer() {
        Some(integer) => Ok(integer.to_i64().ok_or(Reason::Unsupported)?),
        None if value.text().is_some() => Err(Reason::Unsupported.into()),
        None => Err(Reason::Encoding.into()),
    }
}

/// The bytes of the label `label`, which must be there.
fn bytes<'d>(members: &Entries<'d>, label: i64) -> Result<&'d [u8], KeyError> {
    members
        .integer(label)
        .as_ref()
        .and_then(Item::bytes)
        .ok_or_else(|| Reason::Encoding.into())
}

/// Refused where the key carries its private value under `label`.
fn public_alone(members: &Entries<'_>, label: i64) -> Result<(), KeyError> {
    match members.integer(label) {
        Some(_) => Err(Reason::Invalid.into()),
        None => Ok(()),
    }
}

/// An `EC2` key: a point on P-256 or P-384 with both its coordinates.
fn ec2(members: &Entries<'_>) -> Result<PublicKey, KeyError> {
    let curve = match number(members, CRV)? {
        P256 => Curve::P256,
        P384 => Curve::P384,
        _ => return Err(Reason::Unsupported.into()),
    };
    public_alone(members, D)?;
    let x = bytes(members, X)?;
    let y = members.integer(Y).ok_or(Reason::Encoding)?;
    // `y` as a boolean is its sign alone: the point is compressed.
    if y.boolean().is_some() {
        return Err(Reason::Unsupported.into());
    }
    let y = y.bytes().ok_or(Reason::Encoding)?;
    // Where `x` is as long as the curve's coordinate, the point is as long
    // as the curve's only where `y` is too, and `PublicKey::ec` refuses one
    // of another length as invalid; so `x` is the one asked here, which
    // keeps a short `x` and a long `y` from passing as a point together.
    if x.len() != curve.length() {
        return Err(Reason::Invalid.into());
    }
    PublicKey::ec(curve, &[&[0x04][..], x, y].concat())
}

/// An `OKP` key: Ed25519's 32 bytes.
fn okp(members: &Entries<'_>) -> Result<PublicKey, KeyError> {
    if number(members, CRV)? != ED25519 {
        return Err(Reason::Unsupported.into());
    }
    public_alone(members, D)?;
    let x = bytes(members, X)?;
    if x.len() != ED25519_LENGTH {
        return Err(Reason::Invalid.into());
    }
    PublicKey::ed25519(x)
}

/// An `RSA` key: its modulus and public exponent, and no private part.
fn rsa(members: &Entries<'_>) -> Result<PublicKey, KeyError> {
    for label in RSA_PRIVATE {
        public_alone(members, label)?;
    }
    PublicKey::rsa(bytes(members, N)?, bytes(members, E)?)
}

/// An `AKP` key of ML-DSA: its public value, of the parameter set the
/// algorithm names.
fn akp(members: &Entries<'_>, algorithm: Algorithm) -> Result<PublicKey, KeyError> {
    public_alone(members, PRIVATE)?;
    let key = bytes(members, PUBLIC)?;
    match algorithm.key() {
        kind @ (KeyKind::MlDsa44 | KeyKind::MlDsa65 | KeyKind::MlDsa87) => {
            PublicKey::ml_dsa(kind, key)
        }
        _ => Err(Reason::Invalid.into()),
    }
}

#[cfg(test)]
mod tests;

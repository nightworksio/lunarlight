//! A body's digest as RFC 9530 writes it in `Content-Digest` or
//! `Repr-Digest`: a dictionary of algorithms, each with the digest as a
//! byte sequence. A signature that covers the field covers the body, so a
//! receiver checks the body against the field it was signed with.

use lunarlight_http::structured::{Bare, Item, Member, parse_dictionary};
use lunarlight_said::{Message, Name};

use crate::messages;

/// The field the digest of the content a message carries travels in.
pub const CONTENT_DIGEST: &str = "content-digest";
/// The field the digest of the representation travels in, whatever range
/// of it the message carries.
pub const REPR_DIGEST: &str = "repr-digest";

/// An algorithm RFC 9530 registers as fit for a digest an attacker may
/// choose the body of. `md5`, `sha`, `unixsum` and `unixcksum` are not:
/// a field naming only them names nothing a receiver can trust.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hash {
    /// SHA-256, `sha-256`.
    Sha256,
    /// SHA-512, `sha-512`.
    Sha512,
}

impl Hash {
    /// Its key in a digest field.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Sha256 => "sha-256",
            Self::Sha512 => "sha-512",
        }
    }

    /// The algorithm a digest field's `key` names, where it is one of
    /// these. Keys carry no case in RFC 9530's registry, but a structured
    /// field's keys are lower case, so only that is read.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Sha256, Self::Sha512]
            .into_iter()
            .find(|hash| hash.key() == key)
    }

    /// The hash it is, which its digest is taken with.
    const fn hash(self) -> lunarlight_crypto::Hash {
        match self {
            Self::Sha256 => lunarlight_crypto::Hash::Sha256,
            Self::Sha512 => lunarlight_crypto::Hash::Sha512,
        }
    }

    /// The digest of `body`.
    #[must_use]
    pub fn digest(self, body: &[u8]) -> Vec<u8> {
        self.hash().digest(body)
    }

    /// The field's value naming `body` by this algorithm, such as
    /// `sha-256=:RK/0qy18MlBSVnWgjwz6lZEWjP/lF5HF9bvEF8FabDg=:`.
    #[must_use]
    pub fn field(self, body: &[u8]) -> String {
        let written = Bare::Bytes(self.digest(body)).write().unwrap_or_default();
        format!("{}={written}", self.key())
    }
}

/// Why a digest field does not name a body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DigestError {
    /// The field is longer than the caller reads.
    TooLong {
        /// The most bytes read.
        most: usize,
    },
    /// The field is not a dictionary of algorithms.
    Malformed,
    /// The field names no algorithm of [`Hash`](enum@Hash), so nothing in it can be
    /// trusted.
    Unknown,
    /// A digest of a known algorithm is not the body's.
    Mismatch {
        /// The algorithm whose digest differs.
        hash: Hash,
    },
}

impl DigestError {
    /// The reason's kind, in `snake_case`, as a vector expects it.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::Malformed => "malformed",
            Self::Unknown => "unknown",
            Self::Mismatch { .. } => "mismatch",
        }
    }
}

impl DigestError {
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLong { most } => messages::digest_too_long(most),
            Self::Malformed => messages::digest_malformed(),
            Self::Unknown => messages::digest_unknown(),
            Self::Mismatch { hash } => messages::digest_mismatch(Name::of(hash.key())),
        }
    }
}

lunarlight_said::says!(DigestError);

impl std::error::Error for DigestError {}

/// Whether the digest field `field`, all its lines joined by `, `, names
/// `body`: it holds at most `most` bytes, at least one digest by a
/// [`Hash`](enum@Hash), and every such digest is `body`'s. Digests by other
/// algorithms are passed over, as RFC 9530 asks of a receiver that does not
/// know them.
///
/// # Errors
///
/// Why it does not, as [`DigestError`] says: the first digest that differs is
/// named.
pub fn check(field: &str, body: &[u8], most: usize) -> Result<Hash, DigestError> {
    if field.len() > most {
        return Err(DigestError::TooLong { most });
    }
    let members = parse_dictionary(field).map_err(|_| DigestError::Malformed)?;
    let mut checked = None;
    for (key, member) in members {
        let Some(hash) = Hash::from_key(&key) else {
            continue;
        };
        let Member::Item(Item {
            bare: Bare::Bytes(written),
            ..
        }) = member
        else {
            return Err(DigestError::Malformed);
        };
        if written != hash.digest(body) {
            return Err(DigestError::Mismatch { hash });
        }
        checked = checked.or(Some(hash));
    }
    checked.ok_or(DigestError::Unknown)
}

#[cfg(test)]
mod tests;

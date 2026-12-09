//! A token as its owner keeps it: the SHA-256 of it, never the token.

use std::fmt;

use lunarlight_secret::Secret;
use sha2::{Digest as _, Sha256};

use crate::error::{Error, Kind};

/// How a kept hash is written before its hex digits.
pub const HASH_PREFIX: &str = "sha256:";

/// The bytes of a SHA-256.
const DIGEST_BYTES: usize = 32;

/// A token as its owner keeps it: its SHA-256, written `sha256:` and 64
/// lowercase hex digits.
///
/// The token goes to whoever presents it and nowhere else, so a copy of a
/// store or a file that keeps its hash yields nothing that can be
/// presented. That holds for a token with enough random bytes in it that
/// it cannot be guessed back from its hash, as every token made here has.
///
/// It prints as it is written: it is no credential. Two are equal where
/// their digests are, compared whatever their first difference.
#[derive(Clone, Copy, Eq)]
pub struct Hash([u8; DIGEST_BYTES]);

impl Hash {
    /// The hash of `token`, the SHA-256 of its UTF-8.
    #[must_use]
    pub fn of(token: &str) -> Self {
        Self(Sha256::digest(token.as_bytes()).into())
    }

    /// The hash `written` names, as [`Display`](fmt::Display) writes one.
    ///
    /// # Errors
    ///
    /// [`Kind::BadHash`] where it is not `sha256:` and 64 lowercase hex
    /// digits: one in capitals is refused, so a hash has one spelling.
    pub fn read(written: &str) -> Result<Self, Error> {
        let mut digest = [0; DIGEST_BYTES];
        written
            .strip_prefix(HASH_PREFIX)
            .filter(|hex| hex.len() == 2 * DIGEST_BYTES)
            .and_then(|hex| base16ct::lower::decode(hex, &mut digest).ok())
            .ok_or(Error::new(Kind::BadHash))?;
        Ok(Self(digest))
    }

    /// Its 64 lowercase hex digits, without the prefix.
    #[must_use]
    pub fn hex(&self) -> String {
        base16ct::lower::encode_string(&self.0)
    }

    /// Whether `token` is the token it is the hash of.
    ///
    /// The digests are compared whatever their first difference, so the
    /// time taken says nothing of where they differ.
    #[must_use]
    pub fn holds(&self, token: &str) -> bool {
        same(&self.0, &Self::of(token).0)
    }

    /// The first of `hashes` that holds `token`, where one does: a token
    /// read against every hash a list keeps, such as the old and the new
    /// one while a token is replaced.
    ///
    /// The token is hashed once, and each hash compared with it whatever
    /// their first difference.
    #[must_use]
    pub fn among<'a>(hashes: impl IntoIterator<Item = &'a Self>, token: &str) -> Option<&'a Self> {
        let presented = Self::of(token);
        hashes.into_iter().find(|hash| same(&hash.0, &presented.0))
    }
}

/// Whether `held` and `presented` are the same digest, comparing every byte
/// whatever the first difference, as a secret's equality does.
fn same(held: &[u8; DIGEST_BYTES], presented: &[u8; DIGEST_BYTES]) -> bool {
    Secret::<Vec<u8>>::new(held.to_vec()) == Secret::new(presented.to_vec())
}

impl PartialEq for Hash {
    fn eq(&self, other: &Self) -> bool {
        same(&self.0, &other.0)
    }
}

/// `sha256:` and its 64 lowercase hex digits, as it is kept.
impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{HASH_PREFIX}{}", self.hex())
    }
}

/// As it is kept, in a tuple of its type's name.
impl fmt::Debug for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Hash({self})")
    }
}

#[cfg(test)]
mod tests;

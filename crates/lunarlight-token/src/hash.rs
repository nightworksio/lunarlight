//! A token as its owner keeps it: the SHA-256 of it, never the token.

use std::fmt;

use lunarlight_crypto::{DIGEST_LENGTH, Digest};
use lunarlight_encoding::decode_hex_lower_into;

use crate::error::{Error, Kind};

/// How a kept hash is written before its hex digits.
pub const HASH_PREFIX: &str = "sha256:";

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
pub struct Hash(Digest);

impl Hash {
    /// The hash of `token`, the SHA-256 of its UTF-8.
    #[must_use]
    pub fn of(token: &str) -> Self {
        Self(Digest::of(token))
    }

    /// The hash `written` names, as [`Display`](fmt::Display) writes one.
    ///
    /// # Errors
    ///
    /// [`Kind::BadHash`] where it is not `sha256:` and 64 lowercase hex
    /// digits: one in capitals is refused, so a hash has one spelling.
    pub fn read(written: &str) -> Result<Self, Error> {
        let hex = written.strip_prefix(HASH_PREFIX);
        Self::read_hex(hex.ok_or(Error::new(Kind::BadHash))?)
    }

    /// The hash whose digits alone are `hex`, as [`hex`](Self::hex) writes
    /// them: for a store that keeps the SHA-256 of a token and no name of
    /// what worked it out.
    ///
    /// Such a store says of no digits what they are, so its caller vouches
    /// that they are a SHA-256. [`read`](Self::read) takes no hash without
    /// its prefix, and this none with it, so neither stands in for the
    /// other.
    ///
    /// # Errors
    ///
    /// [`Kind::BadHash`] where it is not 64 lowercase hex digits.
    pub fn read_hex(hex: &str) -> Result<Self, Error> {
        let mut digest = [0; DIGEST_LENGTH];
        Some(hex)
            .filter(|hex| hex.len() == 2 * DIGEST_LENGTH)
            .and_then(|hex| decode_hex_lower_into(hex, &mut digest))
            .ok_or(Error::new(Kind::BadHash))?;
        Ok(Self(Digest::from_bytes(digest)))
    }

    /// Its 64 lowercase hex digits, without the prefix.
    #[must_use]
    pub fn hex(&self) -> String {
        self.0.hex()
    }

    /// The SHA-256 it is.
    #[must_use]
    pub const fn digest(&self) -> &Digest {
        &self.0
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
/// whatever the first difference, as `secret` compares a credential.
fn same(held: &Digest, presented: &Digest) -> bool {
    lunarlight_secret::same(held.as_bytes(), presented.as_bytes())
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

//! A hash named by its algorithm, and the digest of bytes by it.
//!
//! Many formats name the hash a digest of theirs is taken with: a TPM by a
//! number, RFC 9530 by a key such as `sha-256`, a registry by a prefix
//! such as `sha512:`. Each reads its own names, and each asks the same of
//! the hash it named, so the hashes are one enum here and every format
//! maps its names onto it.
//!
//! A hash has one answer, which every library gives, so it is computed
//! here and not through a port. SHA-1 is among them for what names it
//! where nobody chooses what is hashed, such as a TPM's own structures;
//! a digest of what an attacker may choose is taken with SHA-256 or
//! longer.

use sha1::Sha1;
use sha2::{Digest as _, Sha256, Sha384, Sha512};

/// A hash of FIPS 180-4, by which a digest is taken.
///
/// The list is closed: what derives a key with each of them has an arm for
/// each, so that one added here is one its build asks for, and none is taken
/// for another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Hash {
    /// SHA-1, of 20 bytes, for what a format names it in and nobody
    /// chooses the bytes of.
    Sha1,
    /// SHA-256, of 32 bytes.
    Sha256,
    /// SHA-384, of 48 bytes.
    Sha384,
    /// SHA-512, of 64 bytes.
    Sha512,
}

impl Hash {
    /// Every hash, shortest first.
    pub const ALL: [Self; 4] = [Self::Sha1, Self::Sha256, Self::Sha384, Self::Sha512];

    /// Its name as FIPS 180-4 and Web Crypto write it, such as `SHA-256`:
    /// the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sha1 => "SHA-1",
            Self::Sha256 => "SHA-256",
            Self::Sha384 => "SHA-384",
            Self::Sha512 => "SHA-512",
        }
    }

    /// How many bytes its digest is.
    #[must_use]
    pub const fn length(self) -> usize {
        match self {
            Self::Sha1 => 20,
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
        }
    }

    /// The digest of `bytes`, [`length`](Self::length) bytes long.
    #[must_use]
    pub fn digest(self, bytes: &[u8]) -> Vec<u8> {
        match self {
            Self::Sha1 => Sha1::digest(bytes).to_vec(),
            Self::Sha256 => Sha256::digest(bytes).to_vec(),
            Self::Sha384 => Sha384::digest(bytes).to_vec(),
            Self::Sha512 => Sha512::digest(bytes).to_vec(),
        }
    }
}

// A hash is found again by the name `name` writes, in that case alone.
lunarlight_named::named!(Hash);

#[cfg(test)]
mod tests;

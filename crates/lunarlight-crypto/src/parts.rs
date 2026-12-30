//! A digest of a named domain tag and a list of parts, each framed so that
//! no two lists are the same bytes.
//!
//! A program that keeps a digest of several texts, as a fingerprint of a
//! finding or the key an answer is cached under, cannot hash the texts one
//! after the other: `["ab", "c"]` and `["a", "bc"]` would be the same
//! bytes, and so the same digest. So each part is written with its length
//! before it, which tells where it ends, and the digest is taken of what
//! the parts make. The tag goes first, framed as a part is, so that a
//! digest of one kind of thing is never taken for another kind's with the
//! same parts, and no tag can run on into the first part: a tag written
//! bare, with the parts after it, gives the same bytes for the tag `a` and
//! a first part that begins with what `a`'s framing would add.
//!
//! The framing is a named option, never a default, because a digest that
//! is kept, beside a file or by a service that compares it on its next
//! run, cannot change: a program that already keeps digests framed one way
//! names that way, and every way such digests are kept is here.
//!
//! - [`Framing::Netstring`]: a part is its length in bytes in decimal, `:`,
//!   its bytes, and `,`, as D. J. Bernstein's netstrings are. The length
//!   has no leading zero, so `0:,` is the empty part.
//! - [`Framing::LittleEndian`]: a part is its length in bytes as an
//!   unsigned 64-bit integer in eight bytes, least significant first, then
//!   its bytes.
//! - [`Framing::BigEndian`]: the same, most significant first.
//!
//! Each of the three is prefix-free: read from its start, the framing says
//! where each part ends, so two lists that differ in a part, in the order
//! of their parts or in how many there are, are different bytes. The
//! length of a fixed width is read with no parser at all, which is why a
//! new use is best served by [`Framing::BigEndian`], the byte order a
//! length is written in on the wire.
//!
//! [`Parts::untagged`] frames the parts under no tag, only so that a
//! program that kept such digests before it named a tag keeps them.
//! [`Digest::of`] is the SHA-256 of bytes as they are, one whole text or
//! file, which needs no framing.
//!
//! The digest is SHA-256, written as 64 lower-case hexadecimal digits
//! ([`Digest::hex`]) or as the first 32 of them ([`Digest::half_hex`]), the
//! first 16 bytes: half a SHA-256 still tells apart every text a program
//! keeps one for, and is half as long in a file that keeps one for every
//! line.

use std::fmt;

use sha2::{Digest as _, Sha256};

/// The bytes of a [`Digest`]: SHA-256's 32.
pub const DIGEST_LENGTH: usize = 32;

/// How each part, the tag first, is written before it is hashed. Every
/// framing is prefix-free, so no two lists of parts are the same bytes;
/// which one a digest is taken with is part of what the digest is, and a
/// kept digest keeps its framing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Framing {
    /// `<length in decimal>:<bytes>,`.
    Netstring,
    /// The length as eight bytes, least significant first, then the bytes.
    LittleEndian,
    /// The length as eight bytes, most significant first, then the bytes.
    BigEndian,
}

impl Framing {
    /// Every framing.
    pub const ALL: [Self; 3] = [Self::Netstring, Self::LittleEndian, Self::BigEndian];

    /// The name the vectors and the twins give the framing:
    /// `netstring`, `little_endian` or `big_endian`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Netstring => "netstring",
            Self::LittleEndian => "little_endian",
            Self::BigEndian => "big_endian",
        }
    }
}

// A framing is found again by the name `name` writes.
lunarlight_named::named!(Framing);

/// A digest being taken: the tag, then each part in the order it was
/// handed over, each framed as its [`Framing`] says.
///
/// The parts are hashed as they come and never kept, so a long part costs
/// no copy, and nothing of them is printed: a part may be someone's
/// address or a value that is someone else's to show.
#[derive(Clone)]
pub struct Parts {
    framing: Framing,
    hash: Sha256,
}

impl Parts {
    /// A digest under `tag`, which names what is digested and the version
    /// of how, such as `app/fingerprint/1`, and is framed as the first
    /// part.
    #[must_use]
    pub fn new(framing: Framing, tag: &str) -> Self {
        let mut parts = Self::untagged(framing);
        parts.push(tag);
        parts
    }

    /// A digest of the parts alone, under no tag: only for a program that
    /// keeps digests it took before it named a tag, which cannot change.
    /// The list is still framed, so no two lists are the same bytes, but
    /// nothing tells such a digest from another kind's of the same parts,
    /// so a new use takes [`new`](Self::new) and a tag.
    #[must_use]
    pub fn untagged(framing: Framing) -> Self {
        Self {
            framing,
            hash: Sha256::new(),
        }
    }

    /// The digest with `part` added after those before it.
    #[must_use]
    pub fn part(mut self, part: impl AsRef<[u8]>) -> Self {
        self.push(part);
        self
    }

    /// Adds `part` after those before it, for a list that is built in a
    /// loop.
    pub fn push(&mut self, part: impl AsRef<[u8]>) -> &mut Self {
        let part = part.as_ref();
        // A `usize` holds no more than a `u64` on any target Rust builds
        // for, so the length is never cut short.
        let length = u64::try_from(part.len()).unwrap_or(u64::MAX);
        match self.framing {
            Framing::Netstring => {
                self.hash.update(length.to_string());
                self.hash.update(b":");
                self.hash.update(part);
                self.hash.update(b",");
            }
            Framing::LittleEndian => {
                self.hash.update(length.to_le_bytes());
                self.hash.update(part);
            }
            Framing::BigEndian => {
                self.hash.update(length.to_be_bytes());
                self.hash.update(part);
            }
        }
        self
    }

    /// The SHA-256 of the tag and the parts as they were framed.
    #[must_use]
    pub fn digest(self) -> Digest {
        Digest(self.hash.finalize().into())
    }
}

impl fmt::Debug for Parts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Parts")
            .field("framing", &self.framing)
            .finish_non_exhaustive()
    }
}

/// A SHA-256: of a tag and its parts, as [`Parts`] framed them, or of
/// bytes as they are ([`Digest::of`]).
///
/// It prints as its 64 hexadecimal digits: a digest tells nothing of its
/// parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Digest([u8; DIGEST_LENGTH]);

impl Digest {
    /// The SHA-256 of `bytes` as they are, with no tag and no framing: the
    /// digest of one whole text or file, such as a body a header carries
    /// the digest of.
    #[must_use]
    pub fn of(bytes: impl AsRef<[u8]>) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    /// The digest whose bytes are `bytes`, such as one kept as bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; DIGEST_LENGTH]) -> Self {
        Self(bytes)
    }

    /// The digest's 32 bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; DIGEST_LENGTH] {
        &self.0
    }

    /// The digest as 64 lower-case hexadecimal digits.
    #[must_use]
    pub fn hex(&self) -> String {
        lunarlight_encoding::encode_hex(&self.0)
    }

    /// The first 16 bytes of the digest as 32 lower-case hexadecimal
    /// digits, the first half of [`hex`](Self::hex).
    #[must_use]
    pub fn half_hex(&self) -> String {
        let (half, _) = self.0.split_at(DIGEST_LENGTH / 2);
        lunarlight_encoding::encode_hex(half)
    }
}

/// The SHA-256 of bytes that come a piece at a time, as they are: what
/// [`Digest::of`] answers of them all, for what is never held whole.
///
/// ```
/// use lunarlight_crypto::{Digest, Digesting};
///
/// let mut digesting = Digesting::new();
/// digesting.take("one ");
/// digesting.take("two");
/// assert_eq!(digesting.digest(), Digest::of("one two"));
/// ```
#[derive(Clone, Default)]
pub struct Digesting(Sha256);

impl Digesting {
    /// The digest of no byte yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the bytes that come next.
    pub fn take(&mut self, piece: impl AsRef<[u8]>) {
        self.0.update(piece);
    }

    /// The digest of the bytes it took.
    #[must_use]
    pub fn digest(self) -> Digest {
        Digest(self.0.finalize().into())
    }
}

/// Nothing of what it took.
impl fmt::Debug for Digesting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Digesting").finish_non_exhaustive()
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.hex())
    }
}

#[cfg(test)]
mod tests;

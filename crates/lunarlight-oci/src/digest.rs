//! What a registry addresses content by: the digest of its bytes.

use std::fmt;

use lunarlight_crypto::Hash;

use crate::error::{Error, Kind};

/// The most bytes of a digest read: an algorithm's name and the longest
/// value a registered algorithm has, with room. A digest is checked against
/// this before it is read.
pub const MOST_DIGEST: usize = 256;

/// An algorithm a digest is computed with.
///
/// Only the two the OCI image specification registers. A digest of another
/// cannot be computed here, so it cannot be checked, and content that
/// cannot be checked is not taken on the registry's word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Algorithm {
    /// SHA-256, which every registry computes.
    Sha256,
    /// SHA-512.
    Sha512,
}

impl Algorithm {
    /// The algorithm as a digest names it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sha256 => "sha256",
            Self::Sha512 => "sha512",
        }
    }

    /// The hash it is.
    const fn hash(self) -> Hash {
        match self {
            Self::Sha256 => Hash::Sha256,
            Self::Sha512 => Hash::Sha512,
        }
    }

    /// How many hexadecimal digits its value is written in: two to a byte.
    const fn digits(self) -> usize {
        self.hash().length().saturating_mul(2)
    }

    /// The value of `bytes`, in lower-case hexadecimal.
    fn hex(self, bytes: &[u8]) -> String {
        lunarlight_encoding::encode_hex(&self.hash().digest(bytes))
    }
}

impl fmt::Display for Algorithm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A content digest, such as `sha256:` and 64 hexadecimal digits.
///
/// A registry names the digest of what it serves in a header, and that
/// header is its claim; the digest of the bytes that arrived is the fact.
/// So a digest is made from bytes with [`of`](Self::of), and what a
/// registry answers is held to the digest it was asked by with
/// [`check`](Self::check), and never the other way round.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Digest {
    algorithm: Algorithm,
    hex: String,
}

impl Digest {
    /// The digest of `bytes` by `algorithm`.
    #[must_use]
    pub fn of(algorithm: Algorithm, bytes: &[u8]) -> Self {
        Self {
            algorithm,
            hex: algorithm.hex(bytes),
        }
    }

    /// The SHA-256 digest of `bytes`, which is what a registry addresses
    /// what is pushed to it by.
    #[must_use]
    pub fn sha256(bytes: &[u8]) -> Self {
        Self::of(Algorithm::Sha256, bytes)
    }

    /// `text` read as a digest, as the OCI image specification writes one:
    /// an algorithm of lower-case letters and digits, parts of it joined by
    /// `+`, `.`, `_` or `-`, then `:` and its encoded value. A registered
    /// algorithm's value is its lower-case hexadecimal, of its length.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] for no text, [`Kind::TooLong`] past
    /// [`MOST_DIGEST`], [`Kind::BadDigest`] where it is not written so, and
    /// [`Kind::UnsupportedAlgorithm`] where it is, by an algorithm other
    /// than SHA-256 and SHA-512.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        if text.len() > MOST_DIGEST {
            return Err(Error::new(Kind::TooLong));
        }
        let (name, encoded) = text
            .split_once(':')
            .ok_or_else(|| Error::new(Kind::BadDigest))?;
        let parts_written = name.split(['+', '.', '_', '-']).all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        });
        let encoded_written = !encoded.is_empty()
            && encoded
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'=' | b'_' | b'-'));
        if !parts_written || !encoded_written {
            return Err(Error::new(Kind::BadDigest));
        }
        let algorithm = match name {
            "sha256" => Algorithm::Sha256,
            "sha512" => Algorithm::Sha512,
            _ => return Err(Error::new(Kind::UnsupportedAlgorithm)),
        };
        let hex = encoded.len() == algorithm.digits()
            && encoded
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'));
        if !hex {
            return Err(Error::new(Kind::BadDigest));
        }
        Ok(Self {
            algorithm,
            hex: encoded.to_owned(),
        })
    }

    /// The algorithm it was computed with.
    #[must_use]
    pub const fn algorithm(&self) -> Algorithm {
        self.algorithm
    }

    /// Its value, in lower-case hexadecimal.
    #[must_use]
    pub fn encoded(&self) -> &str {
        &self.hex
    }

    /// Whether `bytes` are what it addresses: their digest, computed by its
    /// algorithm, is it.
    ///
    /// # Errors
    ///
    /// [`Kind::WrongDigest`] where they are not.
    pub fn check(&self, bytes: &[u8]) -> Result<(), Error> {
        if Self::of(self.algorithm, bytes) == *self {
            Ok(())
        } else {
            Err(Error::new(Kind::WrongDigest))
        }
    }
}

/// `sha256:…`, as a registry addresses content by it.
impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.algorithm, self.hex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The digest of `{}`, as the OCI image specification gives it for its
    /// empty descriptor.
    const EMPTY_JSON: &str =
        "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";

    #[test]
    fn digests_the_empty_config_as_oci_names_it() {
        let digest = Digest::sha256(b"{}");
        assert_eq!(digest.to_string(), EMPTY_JSON);
        assert_eq!(Digest::parse(EMPTY_JSON), Ok(digest.clone()));
        assert_eq!(digest.algorithm(), Algorithm::Sha256);
        assert_eq!(digest.encoded().len(), 64);
        assert_eq!(digest.check(b"{}"), Ok(()));
        assert_eq!(
            digest.check(b"{ }").map_err(|error| error.reason()),
            Err(Kind::WrongDigest)
        );
    }

    #[test]
    fn digests_by_sha512_too() {
        let digest = Digest::of(Algorithm::Sha512, b"");
        assert!(digest.to_string().starts_with("sha512:cf83e1357eefb8bd"));
        assert_eq!(digest.encoded().len(), 128);
        assert_eq!(Digest::parse(&digest.to_string()), Ok(digest.clone()));
        assert_eq!(digest.check(b""), Ok(()));
        assert_eq!(Algorithm::Sha512.to_string(), "sha512");
    }

    #[test]
    fn refuses_what_is_not_a_digest_it_can_check() {
        let sixty_four = "a".repeat(64);
        let long = format!("sha256:{}", "a".repeat(MOST_DIGEST));
        for (text, kind) in [
            ("", Kind::Empty),
            (long.as_str(), Kind::TooLong),
            ("sha256", Kind::BadDigest),
            ("sha256:", Kind::BadDigest),
            (":abc", Kind::BadDigest),
            ("SHA256:abc", Kind::BadDigest),
            ("sha256+:abc", Kind::BadDigest),
            ("sha256:a b", Kind::BadDigest),
            ("sha256:abc", Kind::BadDigest),
            // Not written as the grammar says, before it is asked whether
            // the algorithm is one that is checked.
            ("md5:", Kind::BadDigest),
            ("md5:a!", Kind::BadDigest),
            (
                "md5:d41d8cd98f00b204e9800998ecf8427e",
                Kind::UnsupportedAlgorithm,
            ),
            (
                "multihash+base58:QmRZxt2b1FVZPNqd8hsiykDL3TdBDeTSPX9Kv46HmX4Gx8",
                Kind::UnsupportedAlgorithm,
            ),
        ] {
            assert_eq!(
                Digest::parse(text).map_err(|error| error.reason()),
                Err(kind),
                "{text}"
            );
        }
        let upper = format!("sha256:{}", "A".repeat(64));
        assert_eq!(
            Digest::parse(&upper).map_err(|e| e.reason()),
            Err(Kind::BadDigest)
        );
        let short = format!("sha512:{sixty_four}");
        assert_eq!(
            Digest::parse(&short).map_err(|e| e.reason()),
            Err(Kind::BadDigest)
        );
        let letters = format!("sha256:{}", "g".repeat(64));
        assert_eq!(
            Digest::parse(&letters).map_err(|e| e.reason()),
            Err(Kind::BadDigest)
        );
        let edge = format!("sha256:{}f", "0".repeat(63));
        assert!(Digest::parse(&edge).is_ok());
        let at_most = format!("sha512:{}", "a".repeat(249));
        assert_eq!(at_most.len(), MOST_DIGEST);
        assert_eq!(
            Digest::parse(&at_most).map_err(|e| e.reason()),
            Err(Kind::BadDigest)
        );
    }
}

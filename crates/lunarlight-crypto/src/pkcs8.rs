//! What an implementation of the ports reads out of a key's PKCS#8, and
//! writes one into, where its library takes a key's private value alone.
//!
//! An Ed25519 key is its seed: a library makes its key from those 32
//! bytes, and a host's WebCrypto imports it from the one PKCS#8 every host
//! takes, the seed after [`ED25519_PKCS8_PREFIX`]. [`Ed25519Pkcs8`] reads
//! the seed out of whatever PKCS#8 a key came in, and the public key it
//! carries beside it, where it carries one, so every implementation reads
//! the same key out of the same bytes, and holds the same public key to
//! it.
//!
//! A scalar on P-256 alone is imported as [`P256_UNPAIRED_PKCS8_PREFIX`]
//! and the scalar: RFC 5915's structure with no point in it, which the
//! host works out.

use std::fmt;

use lunarlight_secret::REDACTED;

use crate::der::{self, Reader, Tag};
use crate::error::{KeyError, Reason};
use crate::private::ED25519_SEED_LENGTH;
use crate::public::{ED25519_LENGTH, MOST_KEY_BYTES};

/// RFC 8410's PKCS#8 of an Ed25519 key up to its seed, with nothing after
/// it: version 0, the algorithm, and the octet string that holds the
/// octet string of the seed. It and the seed are the one form every host
/// imports an Ed25519 key from, and the one OpenSSL writes.
pub const ED25519_PKCS8_PREFIX: [u8; 16] = [
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
];

/// A PKCS#8 of RFC 5915's `ECPrivateKey` on P-256 up to its scalar, with no
/// public point in it: version 0, the algorithm and its curve, and the
/// octet string that holds the key, version 1 and the octet string of the
/// scalar. It and a scalar are a key a host imports and works the point out
/// of.
pub const P256_UNPAIRED_PKCS8_PREFIX: [u8; 35] = [
    0x30, 0x41, 0x02, 0x01, 0x00, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01,
    0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x04, 0x27, 0x30, 0x25, 0x02, 0x01,
    0x01, 0x04, 0x20,
];

/// An Ed25519 key's seed, read out of its PKCS#8, and the public key the
/// PKCS#8 carries beside it, where it carries one.
///
/// The carried key is what the PKCS#8 says, not held to the seed here: an
/// implementation works the public key out of the seed and refuses a key
/// whose carried one is another, as it would sign what nobody checks.
///
/// Its `Debug` shows the seed as redacted: it is the key.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Ed25519Pkcs8<'k> {
    seed: &'k [u8; ED25519_SEED_LENGTH],
    public: Option<&'k [u8; ED25519_LENGTH]>,
}

impl<'k> Ed25519Pkcs8<'k> {
    /// The Ed25519 key the PKCS#8 `der` holds (RFC 5958 and RFC 8410):
    /// version 0, or version 1 with the public key where it carries one,
    /// tagged `[1]` in place of a `BIT STRING` as RFC 5958 has it or a
    /// `BIT STRING` wrapped in `[1]` as some writers write it; the
    /// algorithm Ed25519 with no parameters; the seed in an octet string in
    /// the octet string of the key; and any attributes, which say nothing a
    /// signature needs, passed over.
    ///
    /// # Errors
    ///
    /// [`Reason::TooLarge`] where `der` is longer than
    /// [`MOST_KEY_BYTES`]; [`Reason::Unsupported`] where it holds a key of
    /// another algorithm; [`Reason::Invalid`] where the seed is not
    /// [`ED25519_SEED_LENGTH`] bytes; and [`Reason::Encoding`] where it is
    /// not that structure in DER, the public key of version 1 is not a
    /// `BIT STRING` of [`ED25519_LENGTH`] bytes, version 0 carries one, or
    /// anything follows.
    pub fn read(der: &'k [u8]) -> Result<Self, KeyError> {
        if der.len() > MOST_KEY_BYTES {
            return Err(Reason::TooLarge.into());
        }
        let encoding = || KeyError::new(Reason::Encoding);
        let mut info = Reader::new(der::whole(der, Tag::SEQUENCE).ok_or_else(encoding)?);
        let version = info.version().ok_or_else(encoding)?;
        let mut algorithm = Reader::new(info.element(Tag::SEQUENCE).ok_or_else(encoding)?);
        let key = info.element(Tag::OCTET_STRING).ok_or_else(encoding)?;
        info.optional(Tag::explicit(0));
        let carried = match version {
            0 => None,
            1 => match info.optional(Tag::explicit(1)) {
                Some(wrapped) => Some(der::whole(wrapped, Tag::BIT_STRING).ok_or_else(encoding)?),
                None => info.optional(Tag::implicit(1)),
            },
            _ => return Err(encoding()),
        };
        info.end().ok_or_else(encoding)?;
        if algorithm.element(Tag::OID).ok_or_else(encoding)? != der::ED25519 {
            return Err(Reason::Unsupported.into());
        }
        algorithm.end().ok_or_else(encoding)?;
        let seed = der::whole(key, Tag::OCTET_STRING).ok_or_else(encoding)?;
        let seed = <&[u8; ED25519_SEED_LENGTH]>::try_from(seed)
            .map_err(|_| KeyError::new(Reason::Invalid))?;
        let public = carried
            .map(|content| {
                der::bits(content)
                    .and_then(|bits| <&[u8; ED25519_LENGTH]>::try_from(bits).ok())
                    .ok_or_else(encoding)
            })
            .transpose()?;
        Ok(Self { seed, public })
    }

    /// The seed, which the key is made from.
    #[must_use]
    pub const fn seed(&self) -> &'k [u8; ED25519_SEED_LENGTH] {
        self.seed
    }

    /// The public key the PKCS#8 carries beside the seed, where it carries
    /// one, as it is written.
    #[must_use]
    pub const fn public(&self) -> Option<&'k [u8; ED25519_LENGTH]> {
        self.public
    }
}

impl fmt::Debug for Ed25519Pkcs8<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ed25519Pkcs8")
            .field("seed", &format_args!("{REDACTED}"))
            .field("public", &self.public)
            .finish()
    }
}

#[cfg(test)]
mod tests;

//! Private keys drawn from the source of random bytes, so that a key a
//! certificate is made for comes from nowhere else, and bytes a test chose
//! make the same key in every language.
//!
//! Every key is drawn as the bytes it is made of, in one draw of their
//! length: an Ed25519 key's 32 bytes of seed, and a private scalar on P-256
//! or P-384, the curve's length of bytes read big-endian. A scalar is zero
//! or not below the curve's order only once in four billion draws on
//! P-256, and far more rarely on P-384; such a draw is drawn again, rather
//! than reduced, which would make some scalars likelier than others.

use std::fmt;

#[cfg(feature = "ecdsa")]
use lunarlight_crypto::Curve;
#[cfg(feature = "ed25519")]
use lunarlight_crypto::ED25519_SEED_LENGTH;
use lunarlight_crypto::{KeyKind, PrivateKey};
use lunarlight_rand::{Random, RandomError};
#[cfg(feature = "ed25519")]
use lunarlight_secret::Secret;
#[cfg(any(feature = "ecdh", feature = "ecdsa", feature = "ed25519"))]
use zeroize::Zeroizing;

use crate::RustCrypto;

/// How many times a private scalar is drawn before the source is taken to
/// give none. A draw that is not one is zero or past the curve's order,
/// which 32 random bytes are once in four billion times, so a source that
/// gives four in a row is not a random one.
pub const MOST_SCALAR_DRAWS: usize = 4;

/// Why no key was drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DrawError {
    /// No key of the kind is drawn here: a shared secret, an RSA key or an
    /// ML-DSA key, or a key of a family the build leaves out.
    Unsupported {
        /// The kind that was asked for.
        kind: KeyKind,
    },
    /// The source gave no random bytes.
    Random(RandomError),
    /// Each of the [`MOST_SCALAR_DRAWS`] draws was zero or not below the
    /// curve's order.
    OutOfRange,
}

impl DrawError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as. A source that gave nothing is
    /// named as its own error names it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unsupported { .. } => "unsupported",
            Self::Random(error) => error.kind(),
            Self::OutOfRange => "out_of_range",
        }
    }
}

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { kind } => write!(f, "{kind} is not drawn here"),
            Self::Random(error) => write!(f, "no key was drawn: {error}"),
            Self::OutOfRange => write!(
                f,
                "no key was drawn: none of {MOST_SCALAR_DRAWS} draws was a scalar of the curve"
            ),
        }
    }
}

impl std::error::Error for DrawError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Random(error) => Some(error),
            _ => None,
        }
    }
}

/// What `make` makes of `length` bytes drawn from `random`, drawn again
/// where it makes nothing of them, at most [`MOST_SCALAR_DRAWS`] times. The
/// bytes are zeroed once they are done with.
#[cfg(any(feature = "ecdh", feature = "ecdsa", feature = "ed25519"))]
pub(crate) fn until<R, T>(
    random: &R,
    length: usize,
    mut make: impl FnMut(&[u8]) -> Option<T>,
) -> Result<T, DrawError>
where
    R: Random + ?Sized,
{
    let mut bytes = Zeroizing::new(vec![0; length]);
    for _ in 0..MOST_SCALAR_DRAWS {
        random.fill(&mut bytes).map_err(DrawError::Random)?;
        if let Some(made) = make(&bytes) {
            return Ok(made);
        }
    }
    Err(DrawError::OutOfRange)
}

impl<R: Random> RustCrypto<R> {
    /// A private key of `kind` drawn from the source, written as PKCS#8 as
    /// OpenSSL writes one: an Ed25519 key as its seed alone, and a key on
    /// P-256 or P-384 with its point.
    ///
    /// An Ed25519 key is the [`ED25519_SEED_LENGTH`](lunarlight_crypto::ED25519_SEED_LENGTH)
    /// bytes of one draw. A key on a curve is a draw of the curve's
    /// length of bytes, read big-endian, drawn again where they are zero or
    /// not below the curve's order, at most [`MOST_SCALAR_DRAWS`] times.
    /// Nothing else is drawn, so the same bytes make the same key in every
    /// implementation. The key is named after no secret.
    ///
    /// A key drawn is what a certificate made for a server is signed with:
    ///
    /// ```
    /// use lunarlight_crypto::KeyKind;
    /// use lunarlight_crypto::x509::{Named, SelfSigned};
    /// use lunarlight_crypto_rustcrypto::{Bundling, RustCrypto};
    /// use lunarlight_secret::Secret;
    /// use lunarlight_testkit::{FakeRandom, answered};
    ///
    /// // An application hands it the host's source; a test, bytes it chose.
    /// let crypto = RustCrypto::new(FakeRandom::seeded(7));
    /// let key = crypto.drawn(KeyKind::Ed25519).unwrap();
    /// let asked = SelfSigned::new([Named::dns("localhost").unwrap()]).unwrap();
    /// let certificate = answered(asked.sign(&crypto, &key)).unwrap().unwrap();
    /// assert_eq!(certificate.key(), &crypto.public_half(&key).unwrap());
    ///
    /// // The two as one file, for a server that reads its certificate so.
    /// let password = Secret::new(String::new());
    /// let bundle = crypto.bundled(&certificate, &key, &Bundling::new(&password));
    /// assert!(bundle.is_ok());
    /// ```
    ///
    /// # Errors
    ///
    /// [`DrawError::Unsupported`] for a key of any other kind, or of a
    /// family the build leaves out, which is asked before anything is
    /// drawn; [`DrawError::Random`] where the source gives no bytes; and
    /// [`DrawError::OutOfRange`] where no draw is a scalar of the curve.
    pub fn drawn(&self, kind: KeyKind) -> Result<PrivateKey, DrawError> {
        match kind {
            #[cfg(feature = "ecdsa")]
            KeyKind::Ec(Curve::P256) => crate::ecdsa::p256::drawn(&self.random),
            #[cfg(feature = "ecdsa")]
            KeyKind::Ec(Curve::P384) => crate::ecdsa::p384::drawn(&self.random),
            // Every 32 bytes are a seed, so one draw makes the key.
            #[cfg(feature = "ed25519")]
            KeyKind::Ed25519 => until(&self.random, ED25519_SEED_LENGTH, |seed| {
                PrivateKey::from_ed25519(&Secret::new(seed.to_vec())).ok()
            }),
            _ => Err(DrawError::Unsupported { kind }),
        }
    }
}

#[cfg(test)]
mod tests;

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
//!
//! An RSA key is drawn by its size, as its primes are searched for: how
//! many bytes that takes is the library's own, so the same bytes make the
//! same key only in the same library, and a test holds a drawn RSA key to
//! its shape rather than to its bytes.

use std::fmt;

#[cfg(feature = "ecdsa")]
use lunarlight_crypto::Curve;
#[cfg(feature = "ed25519")]
use lunarlight_crypto::ED25519_SEED_LENGTH;
use lunarlight_crypto::{KeyKind, PrivateKey};
use lunarlight_rand::{Random, RandomError};
#[cfg(feature = "ed25519")]
use lunarlight_secret::Secret;
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "push"))]
use zeroize::Zeroizing;

use crate::RustCrypto;

/// How many times a private scalar is drawn before the source is taken to
/// give none. A draw that is not one is zero or past the curve's order,
/// which 32 random bytes are once in four billion times, so a source that
/// gives four in a row is not a random one.
pub const MOST_SCALAR_DRAWS: usize = 4;

/// The sizes of an RSA key that is drawn, in bits: those every library
/// that draws one draws, AWS-LC's four, each a size a signature is made
/// and checked with ([`FEWEST_RSA_BITS`](lunarlight_crypto::FEWEST_RSA_BITS)
/// to [`MOST_RSA_BITS`](lunarlight_crypto::MOST_RSA_BITS)). A size between
/// them would be one only some implementations draw.
pub const RSA_DRAWN_BITS: [usize; 4] = [2048, 3072, 4096, 8192];

/// The public exponent of an RSA key that is drawn: 65537, the one every
/// library draws with and every verifier takes.
pub const RSA_DRAWN_EXPONENT: u32 = 65537;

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
    /// An RSA key of a size that is not drawn: one of [`RSA_DRAWN_BITS`]
    /// is.
    UnsupportedBits {
        /// The size that was asked for.
        bits: usize,
    },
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
            Self::UnsupportedBits { .. } => "unsupported_bits",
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
            Self::UnsupportedBits { bits } => write!(
                f,
                "an RSA key of {bits} bits is not drawn: one of 2048, 3072, 4096 or 8192 bits is"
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
#[cfg(any(feature = "ecdsa", feature = "ed25519", feature = "push"))]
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
    /// An Ed25519 key is the [`ED25519_SEED_LENGTH`] bytes of one draw. A
    /// key on a curve is a draw of the curve's length of bytes, read
    /// big-endian, drawn again where they are zero or not below the
    /// curve's order, at most [`MOST_SCALAR_DRAWS`] times.
    /// Nothing else is drawn, so the same bytes make the same key in every
    /// implementation. The key is named after no secret. An RSA key is
    /// drawn by its size, with [`RustCrypto::drawn_rsa`].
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

    /// An RSA key of `bits` bits drawn from the source, one of
    /// [`RSA_DRAWN_BITS`], with the public exponent
    /// [`RSA_DRAWN_EXPONENT`], written as PKCS#8 with the two primes and
    /// what is worked out from them, as OpenSSL writes one. The key is
    /// named after no secret.
    ///
    /// The primes are searched for with the `rsa` crate, drawing from the
    /// source as often as the search takes, so the same bytes make the
    /// same key here and nowhere else.
    ///
    /// A signature made with the key here is the same crate's. Its RSA
    /// carries RUSTSEC-2023-0071, the Marvin attack, which reads a private
    /// key from how long the work on it takes: the crate answers it from
    /// 0.10 on, which this build takes, with arithmetic that takes the
    /// same time whatever the key, and AWS-LC's and ring's have stood
    /// against it far longer. So a native process signs with
    /// `lunarlight-crypto-native` where it can, and draws its key there
    /// too; this is the RSA of a target those libraries do not build for.
    ///
    /// ```
    /// use lunarlight_crypto::{Algorithm, Material, SigningKey};
    /// use lunarlight_crypto_rustcrypto::RustCrypto;
    /// use lunarlight_testkit::FakeRandom;
    ///
    /// let crypto = RustCrypto::new(FakeRandom::seeded(7));
    /// let key = crypto.drawn_rsa(2048).unwrap();
    /// let public = crypto.public_half(&key).unwrap();
    /// assert_eq!(public.bits(), 2048);
    /// assert!(matches!(public.material(), Material::Rsa { exponent: [1, 0, 1], .. }));
    /// let signed = crypto.signed(Algorithm::RsaPssSha256, SigningKey::Private(&key), b"hello");
    /// assert_eq!(signed.unwrap().len(), 256);
    /// ```
    ///
    /// # Errors
    ///
    /// [`DrawError::Unsupported`] where the build leaves RSA out, and
    /// [`DrawError::UnsupportedBits`] for a size not among
    /// [`RSA_DRAWN_BITS`], both asked before anything is drawn; and
    /// [`DrawError::Random`] where the source gives no bytes.
    pub fn drawn_rsa(&self, bits: usize) -> Result<PrivateKey, DrawError> {
        #[cfg(feature = "rsa")]
        {
            if !RSA_DRAWN_BITS.contains(&bits) {
                return Err(DrawError::UnsupportedBits { bits });
            }
            crate::keys::drawn(&self.random, bits)
        }
        // A build without RSA draws nothing from its source, whatever the
        // size.
        #[cfg(not(feature = "rsa"))]
        {
            _ = (&self.random, bits);
            Err(DrawError::Unsupported { kind: KeyKind::Rsa })
        }
    }
}

#[cfg(test)]
mod tests;

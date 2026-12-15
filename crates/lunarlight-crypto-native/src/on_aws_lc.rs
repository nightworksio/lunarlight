//! The ports carried out with aws-lc-rs.

use ::aws_lc_rs as lib;
use lib::encoding::AsDer as _;
use lib::rsa::KeySize;
use lunarlight_crypto::PrivateKey;
use lunarlight_crypto_rustcrypto::{DrawError, RustCrypto};
use lunarlight_secret::Secret;

/// How an [`AwsLc`] shows itself.
const SHOWN: &str = "AwsLc";

/// Signs, verifies and seals with aws-lc-rs, over AWS-LC.
///
/// `R` is where a sealed value's nonce is drawn from. With a
/// [`Random`](lunarlight_rand::Random) it is every port it carries; made
/// by [`AwsLc::verifying`], with none, it is the
/// [`Verifier`](lunarlight_crypto::Verifier) alone. What aws-lc-rs does not
/// carry out is done by the `RustCrypto` it holds, which draws from the same
/// source.
#[derive(Clone)]
pub struct AwsLc<R> {
    rest: RustCrypto<R>,
}

/// The implementation the code it shares with ring is written over.
type Native<R> = AwsLc<R>;

/// The ECDSA key pair the PKCS#8 `der` holds, signing under `algorithm`.
fn ecdsa_pair(
    algorithm: &'static lib::signature::EcdsaSigningAlgorithm,
    der: &[u8],
) -> Option<lib::signature::EcdsaKeyPair> {
    lib::signature::EcdsaKeyPair::from_pkcs8(algorithm, der).ok()
}

/// The size AWS-LC draws an RSA key of, for each of the sizes that are
/// drawn, [`RSA_DRAWN_BITS`](lunarlight_crypto_rustcrypto::RSA_DRAWN_BITS).
static RSA_SIZES: [(usize, KeySize); 4] = [
    (2048, KeySize::Rsa2048),
    (3072, KeySize::Rsa3072),
    (4096, KeySize::Rsa4096),
    (8192, KeySize::Rsa8192),
];

impl<R> AwsLc<R> {
    /// An RSA key of `bits` bits drawn by AWS-LC, one of the sizes that are
    /// drawn ([`RSA_DRAWN_BITS`](lunarlight_crypto_rustcrypto::RSA_DRAWN_BITS)),
    /// with the public exponent 65537, written as PKCS#8 with its two
    /// primes and what is worked out from them. The key is named after no
    /// secret.
    ///
    /// AWS-LC searches for the primes with its own source, the system's,
    /// and takes none from outside, so nothing is drawn from the source
    /// this implementation is made with, and a test holds the key to its
    /// shape: its size, its exponent, and a signature its public half
    /// checks. ring draws no RSA key, so [`Ring`](crate::Ring) has no such
    /// call; `lunarlight-crypto-rustcrypto` draws one where neither
    /// library builds.
    ///
    /// # Errors
    ///
    /// [`DrawError::UnsupportedBits`] for any other size, asked before
    /// anything is drawn, and [`DrawError::Unsupported`] where AWS-LC makes
    /// no key, which at a size it draws it always makes.
    pub fn drawn_rsa(&self, bits: usize) -> Result<PrivateKey, DrawError> {
        let size = RSA_SIZES
            .iter()
            .find(|(held, _)| *held == bits)
            .map(|(_, size)| *size)
            .ok_or(DrawError::UnsupportedBits { bits })?;
        lib::rsa::KeyPair::generate(size)
            .ok()
            .and_then(|pair| pair.as_der().ok())
            // The library's buffer is zeroed when it is dropped, and its
            // one copy is the secret's.
            .and_then(|der| PrivateKey::from_pkcs8(Secret::new(der.as_ref().to_vec())).ok())
            .ok_or(DrawError::Unsupported {
                kind: lunarlight_crypto::KeyKind::Rsa,
            })
    }
}

/// What ring and aws-lc-rs carry out alike, its text the module ring's
/// reads by its path.
mod backend {
    include!("backend.rs");
}

#[cfg(test)]
mod tests;

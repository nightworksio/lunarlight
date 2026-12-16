//! The ports carried out with ring.

use ::ring as lib;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_rand::{Random, RandomError};

/// How a [`Ring`] shows itself.
const SHOWN: &str = "Ring";

/// Signs, verifies and seals with ring.
///
/// `R` is where a sealed value's nonce is drawn from. With a
/// [`Random`](lunarlight_rand::Random) it is every port it carries; made
/// by [`Ring::verifying`], with none, it is the
/// [`Verifier`](lunarlight_crypto::Verifier) alone. What ring does not
/// carry out is done by the `RustCrypto` it holds, which draws from the same
/// source.
#[derive(Clone)]
pub struct Ring<R> {
    rest: RustCrypto<R>,
}

/// The implementation the code it shares with aws-lc-rs is written over.
type Native<R> = Ring<R>;

/// A `Ring` is a source of random bytes too, the one it is made with, so a
/// caller that signs with it and draws beside it, a token's identifier or a
/// key's, holds one value rather than the implementation and its source
/// apart. Each draw is the inner source's, so a test that hands it a
/// chosen source reads back the bytes it chose.
impl<R: Random> Random for Ring<R> {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        self.random().fill(bytes)
    }
}

/// The ECDSA key pair the PKCS#8 `der` holds, signing under `algorithm`.
/// ring blinds the key as it reads it, with bytes from the system.
fn ecdsa_pair(
    algorithm: &'static lib::signature::EcdsaSigningAlgorithm,
    der: &[u8],
) -> Option<lib::signature::EcdsaKeyPair> {
    let system = lib::rand::SystemRandom::new();
    lib::signature::EcdsaKeyPair::from_pkcs8(algorithm, der, &system).ok()
}

/// What ring and aws-lc-rs carry out alike.
#[path = "backend.rs"]
mod backend;

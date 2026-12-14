//! The ports carried out with aws-lc-rs.

use ::aws_lc_rs as lib;
use lunarlight_crypto_rustcrypto::RustCrypto;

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

/// What ring and aws-lc-rs carry out alike, its text the module ring's
/// reads by its path.
mod backend {
    include!("backend.rs");
}

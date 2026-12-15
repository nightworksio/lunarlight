//! The implementation, and what it holds.

use std::fmt;

use lunarlight_crypto_rustcrypto::RustCrypto;

/// Signs, verifies, seals and agrees secrets with the host's WebCrypto.
///
/// `R` is where a sealed value's nonce, a push message's key and a coded
/// body's salt are drawn from: the host's `crypto.getRandomValues` in a
/// Worker, through `lunarlight-rand`'s `SystemRandom`, and bytes it chose
/// in a test. With a [`Random`](lunarlight_rand::Random) it is every port
/// it carries; made by [`WebCrypto::verifying`], with none, it is the
/// [`Signer`](lunarlight_crypto::Signer), the
/// [`Verifier`](lunarlight_crypto::Verifier) and the
/// [`KeyAgreement`](lunarlight_crypto::KeyAgreement), which draw nothing of
/// it: a signature that draws draws from WebCrypto's own source. What
/// WebCrypto does not carry out is done by the `RustCrypto` it holds, which
/// draws from the same source.
#[derive(Clone)]
pub struct WebCrypto<R> {
    pub(crate) rest: RustCrypto<R>,
}

impl WebCrypto<()> {
    /// An implementation that signs, checks signatures and agrees secrets,
    /// which is all that draws nothing from a source of its own.
    #[must_use]
    pub fn verifying() -> Self {
        Self::new(())
    }
}

impl<R> WebCrypto<R> {
    /// An implementation that draws from `random`.
    #[must_use]
    pub fn new(random: R) -> Self {
        Self {
            rest: RustCrypto::new(random),
        }
    }

    /// The source its random bytes are drawn from.
    #[must_use]
    pub const fn random(&self) -> &R {
        self.rest.random()
    }
}

/// Shows what it is, and nothing of the source of random bytes.
impl<R> fmt::Debug for WebCrypto<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebCrypto").finish_non_exhaustive()
    }
}

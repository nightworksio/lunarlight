//! A signature made over a message's base, and one checked, through the
//! signing ports of `lunarlight-crypto`.
//!
//! The crate reads no key and does no cryptography of its own: the host
//! hands in the implementation that signs or verifies, and the key. What
//! is checked here is that the signature's `alg` parameter, where it has
//! one, names the algorithm the key is used with. RFC 9421 (section 3.2)
//! has the verifier take the algorithm from what it knows of the key, and
//! never from the parameter alone; a parameter that names another one is
//! a signature that was not made the way it says, so it is refused.

use std::fmt;
use std::future::Future;

use lunarlight_crypto::{Algorithm, CryptoError, Signer, SigningKey, Verifier, VerifyingKey};

use super::{BaseError, Input, Message, Presented};

/// Why a signature could not be made or checked.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SignatureError {
    /// No base can be made of the message.
    Base(BaseError),
    /// The signature's `alg` parameter names another algorithm than the
    /// one the key is used with, or one HTTP message signatures give no
    /// name.
    Algorithm {
        /// The algorithm the key is used with.
        used: Algorithm,
    },
    /// The implementation refused the key or the algorithm.
    Crypto(CryptoError),
}

impl SignatureError {
    /// The reason's kind, in `snake_case`, as a vector expects it: a base
    /// error's own kind, `algorithm`, or `crypto`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Base(error) => error.kind(),
            Self::Algorithm { .. } => "algorithm",
            Self::Crypto(_) => "crypto",
        }
    }
}

impl fmt::Display for SignatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Base(error) => error.fmt(f),
            Self::Algorithm { used } => write!(
                f,
                "the signature's alg parameter does not name {used}, the algorithm its key is used with"
            ),
            Self::Crypto(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SignatureError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Base(error) => Some(error),
            Self::Algorithm { .. } => None,
            Self::Crypto(error) => Some(error),
        }
    }
}

impl From<BaseError> for SignatureError {
    fn from(error: BaseError) -> Self {
        Self::Base(error)
    }
}

impl From<CryptoError> for SignatureError {
    fn from(error: CryptoError) -> Self {
        Self::Crypto(error)
    }
}

impl Input {
    /// The signature of `message` by `key` under `algorithm`, made by
    /// `signer`: the bytes [`Input::fields`] sends.
    ///
    /// The base is made before the future is returned, so the future holds
    /// the base and not the message.
    ///
    /// # Errors
    ///
    /// No base can be made of the message, the input's `alg` parameter
    /// names another algorithm, or the signer refuses the key or the
    /// algorithm.
    pub fn sign(
        &self,
        signer: &impl Signer,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &Message<'_>,
    ) -> impl Future<Output = Result<Vec<u8>, SignatureError>> + Send {
        let base = self
            .agrees(algorithm)
            .and_then(|()| Ok(self.base(message)?));
        async move {
            let base = base?;
            Ok(signer.sign(algorithm, key, base.expose()).await?)
        }
    }

    /// Nothing where the `alg` parameter is absent or names `algorithm`.
    fn agrees(&self, algorithm: Algorithm) -> Result<(), SignatureError> {
        match self.alg() {
            Some(named) if Some(named) != algorithm.http() => {
                Err(SignatureError::Algorithm { used: algorithm })
            }
            _ => Ok(()),
        }
    }
}

impl Presented {
    /// Whether the signature is `key`'s, under `algorithm`, of `message`'s
    /// base, as `verifier` checks it.
    ///
    /// The algorithm is the one the receiver knows the key by. A signature
    /// that does not hold is `Ok(false)`; it is checked only after it
    /// [`meets`](Presented::meets) what the receiver demands of it.
    ///
    /// # Errors
    ///
    /// No base can be made of the message, the signature's `alg` parameter
    /// names another algorithm, or the verifier refuses the key or the
    /// algorithm.
    pub fn verify(
        &self,
        verifier: &impl Verifier,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &Message<'_>,
    ) -> impl Future<Output = Result<bool, SignatureError>> + Send {
        let base = self
            .input()
            .agrees(algorithm)
            .and_then(|()| Ok(self.base(message)?));
        let signature = self.signature();
        async move {
            let base = base?;
            Ok(verifier
                .verify(algorithm, key, base.expose(), signature)
                .await?)
        }
    }
}

#[cfg(test)]
mod tests;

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
//!
//! A signature is verified only once it
//! [meets](super::Presented::meets) what its receiver demands, and one
//! that does not hold is an error, so that no caller takes it by leaving
//! an answer unread.

use std::future::Future;

use lunarlight_crypto::{Algorithm, CryptoError, Signer, SigningKey, Verifier, VerifyingKey};

use crate::messages;

use super::{BaseError, Input, Message, Met};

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
    /// The signature does not hold: it is not the key's of the message's
    /// base.
    Forged,
}

impl SignatureError {
    /// The reason's kind, in `snake_case`, as a vector expects it: a base
    /// error's own kind, `algorithm`, `crypto` or `forged`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Base(error) => error.kind(),
            Self::Algorithm { .. } => "algorithm",
            Self::Crypto(_) => "crypto",
            Self::Forged => "forged",
        }
    }
}

impl SignatureError {
    fn message(&self) -> lunarlight_said::Message<'_> {
        match self {
            Self::Base(error) => error.message(),
            Self::Algorithm { used } => messages::algorithm_parameter(used),
            Self::Crypto(error) => lunarlight_said::Message::of(error),
            Self::Forged => messages::forged_signature(),
        }
    }
}

lunarlight_said::says!(SignatureError);

impl std::error::Error for SignatureError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Base(error) => Some(error),
            Self::Algorithm { .. } | Self::Forged => None,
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

impl Met<'_> {
    /// Nothing where the signature is `key`'s, under `algorithm`, of
    /// `message`'s base, as `verifier` checks it.
    ///
    /// The algorithm is the one the receiver knows the key by.
    ///
    /// # Errors
    ///
    /// No base can be made of the message, the signature's `alg` parameter
    /// names another algorithm, the verifier refuses the key or the
    /// algorithm, or the signature does not hold, which is
    /// [`SignatureError::Forged`].
    pub fn verify(
        &self,
        verifier: &impl Verifier,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &Message<'_>,
    ) -> impl Future<Output = Result<(), SignatureError>> + Send {
        let presented = self.presented();
        let base = presented
            .input()
            .agrees(algorithm)
            .and_then(|()| Ok(presented.base(message)?));
        let signature = presented.signature();
        async move {
            let base = base?;
            let holds = verifier
                .verify(algorithm, key, base.expose(), signature)
                .await?;
            if holds {
                Ok(())
            } else {
                Err(SignatureError::Forged)
            }
        }
    }
}

#[cfg(test)]
mod tests;

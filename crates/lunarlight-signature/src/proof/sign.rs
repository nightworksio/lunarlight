//! A proof made and checked through the signing ports of
//! `lunarlight-crypto`: the host hands in what signs or verifies, and the
//! key. The cryptosuite signs with Ed25519 and nothing else, so no
//! algorithm is asked for.
//!
//! A proof is verified only once it [meets](super::Shown::meets) what its
//! receiver demands, and one that does not hold is an error, so that no
//! caller takes it by leaving an answer unread.

use std::future::Future;

use lunarlight_crypto::{Algorithm, CryptoError, Signer, SigningKey, Verifier, VerifyingKey};
use lunarlight_said::Message;

use crate::messages;

use super::{Met, SIGNATURE_LENGTH, Unproved};

/// Why a proof could not be checked, or does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SignatureError {
    /// The implementation refused the key or does not check Ed25519.
    Crypto(CryptoError),
    /// The proof does not hold: its signature is not the key's of the
    /// document and its options.
    Forged,
}

impl SignatureError {
    /// The reason's kind, in `snake_case`, as a vector expects it: `crypto`
    /// or `forged`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Crypto(_) => "crypto",
            Self::Forged => "forged",
        }
    }
}

impl SignatureError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Crypto(error) => Message::of(error),
            Self::Forged => messages::forged_proof(),
        }
    }
}

lunarlight_said::says!(SignatureError);

impl std::error::Error for SignatureError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Crypto(error) => Some(error),
            Self::Forged => None,
        }
    }
}

impl From<CryptoError> for SignatureError {
    fn from(error: CryptoError) -> Self {
        Self::Crypto(error)
    }
}

impl Unproved {
    /// The document carrying its proof, signed by `key` through `signer`.
    ///
    /// # Errors
    ///
    /// The signer refuses the key or does not sign with Ed25519, or what
    /// it answers is not an Ed25519 signature, which is
    /// [`CryptoError::Refused`]: the document would carry a proof no
    /// reader takes.
    pub fn sign(
        &self,
        signer: &impl Signer,
        key: SigningKey<'_>,
    ) -> impl Future<Output = Result<String, CryptoError>> + Send {
        let signing = signer.sign(Algorithm::Ed25519, key, self.message());
        async move {
            let signature = signing.await?;
            if signature.len() != SIGNATURE_LENGTH {
                return Err(CryptoError::Refused {
                    name: key.name().map(str::to_owned),
                });
            }
            Ok(self.proved(&signature))
        }
    }
}

impl Met<'_> {
    /// Nothing where the proof's signature is `key`'s, as `verifier`
    /// checks it.
    ///
    /// The key is the one the receiver found for the proof's
    /// [`method`](super::Shown::method).
    ///
    /// # Errors
    ///
    /// The verifier refuses the key or does not check Ed25519, or the
    /// proof does not hold, which is [`SignatureError::Forged`].
    pub fn verify(
        &self,
        verifier: &impl Verifier,
        key: VerifyingKey<'_>,
    ) -> impl Future<Output = Result<(), SignatureError>> + Send {
        let shown = self.shown();
        let checking = verifier.verify(Algorithm::Ed25519, key, shown.message(), shown.signature());
        async move {
            if checking.await? {
                Ok(())
            } else {
                Err(SignatureError::Forged)
            }
        }
    }
}

#[cfg(test)]
mod tests;

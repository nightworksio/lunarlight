//! A signature made over a request's signing string, and one checked,
//! through the signing ports of `lunarlight-crypto`.
//!
//! The algorithm is the one the caller knows the key to be used with.
//! `hs2019`, and a header that names no algorithm, leave it at that. A
//! name that says the algorithm itself must say that one: a signature that
//! names another was not made the way it says, so it is refused.
//!
//! The ports sign and verify an ECDSA signature as its two numbers at the
//! full length of the curve. The header carries it as DER, as the
//! libraries its senders use write it, so it is converted here.
//!
//! A signature is verified only once it
//! [meets](super::Presented::meets) what its receiver demands, and one
//! that does not hold is an error, so that no caller takes it by leaving
//! an answer unread.

use std::future::Future;

use lunarlight_crypto::{
    Algorithm, CryptoError, KeyKind, Signer, SigningKey, Verifier, VerifyingKey,
};
use lunarlight_said::Message;

use crate::messages;

use super::{CheckError, Input, Met, Request};

/// Why a signature could not be made or checked.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SignatureError {
    /// No signing string can be made of the request, or no header written.
    Refused(CheckError),
    /// The header's `algorithm` names another algorithm than the one the
    /// key is used with.
    Algorithm {
        /// The algorithm the key is used with.
        used: Algorithm,
    },
    /// The implementation refused the key or the algorithm.
    Crypto(CryptoError),
    /// The signature does not hold: it is not the key's of the request's
    /// signing string, or it is an ECDSA signature that is not DER.
    Forged,
}

impl SignatureError {
    /// The reason's kind, in `snake_case`, as a vector expects it: a
    /// refusal's own kind, `algorithm`, `crypto` or `forged`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Refused(refused) => refused.kind(),
            Self::Algorithm { .. } => "algorithm",
            Self::Crypto(_) => "crypto",
            Self::Forged => "forged",
        }
    }
}

impl SignatureError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Refused(refused) => refused.message(),
            Self::Algorithm { used } => messages::algorithm_draft(used),
            Self::Crypto(error) => Message::of(error),
            Self::Forged => messages::forged_signature(),
        }
    }
}

lunarlight_said::says!(SignatureError);

impl std::error::Error for SignatureError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Refused(refused) => Some(refused),
            Self::Algorithm { .. } | Self::Forged => None,
            Self::Crypto(error) => Some(error),
        }
    }
}

impl From<CheckError> for SignatureError {
    fn from(refused: CheckError) -> Self {
        Self::Refused(refused)
    }
}

impl From<CryptoError> for SignatureError {
    fn from(error: CryptoError) -> Self {
        Self::Crypto(error)
    }
}

impl Input {
    /// The `Signature` header of `request`, signed by `key` under
    /// `algorithm` through `signer`.
    ///
    /// The signing string is made before the future is returned, so the
    /// future holds it and not the request.
    ///
    /// # Errors
    ///
    /// No signing string can be made of the request or no header written,
    /// the input's algorithm names another one, or the signer refuses the
    /// key or the algorithm.
    pub fn sign(
        &self,
        signer: &impl Signer,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        request: &Request<'_>,
    ) -> impl Future<Output = Result<String, SignatureError>> + Send {
        let string = self
            .agrees(algorithm)
            // A header that cannot be written is found before anything is
            // signed.
            .and_then(|()| Ok(self.header(&[]).map(drop)?))
            .and_then(|()| Ok(self.signing_string(request)?));
        async move {
            let string = string?;
            let signature = signer.sign(algorithm, key, string.expose()).await?;
            let signature = match algorithm.key() {
                KeyKind::Ec(curve) => {
                    curve
                        .signature_to_der(&signature)
                        .ok_or(CryptoError::Refused {
                            name: key.name().map(str::to_owned),
                        })?
                }
                _ => signature,
            };
            Ok(self.header(&signature)?)
        }
    }

    /// Nothing where the algorithm's name is absent, leaves the algorithm
    /// to the key, or means `algorithm`.
    fn agrees(&self, algorithm: Algorithm) -> Result<(), SignatureError> {
        match self.algorithm().and_then(super::AlgorithmName::algorithm) {
            Some(named) if named != algorithm => Err(SignatureError::Algorithm { used: algorithm }),
            _ => Ok(()),
        }
    }
}

impl Met<'_> {
    /// Nothing where the signature is `key`'s, under `algorithm`, of
    /// `request`'s signing string, as `verifier` checks it.
    ///
    /// The algorithm is the one the receiver knows the key by.
    ///
    /// # Errors
    ///
    /// No signing string can be made of the request, the header's
    /// algorithm names another one, the verifier refuses the key or the
    /// algorithm, or the signature does not hold, an ECDSA signature that
    /// is not DER among them, which is [`SignatureError::Forged`].
    pub fn verify(
        &self,
        verifier: &impl Verifier,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        request: &Request<'_>,
    ) -> impl Future<Output = Result<(), SignatureError>> + Send {
        let presented = self.presented();
        let string = presented
            .input()
            .agrees(algorithm)
            .and_then(|()| Ok(presented.signing_string(request)?));
        let signature = match algorithm.key() {
            KeyKind::Ec(curve) => curve.signature_from_der(presented.signature()),
            _ => Some(presented.signature().to_vec()),
        };
        async move {
            let string = string?;
            let signature = signature.ok_or(SignatureError::Forged)?;
            let holds = verifier
                .verify(algorithm, key, string.expose(), &signature)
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

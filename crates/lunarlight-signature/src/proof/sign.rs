//! A proof made and checked through the signing ports of
//! `lunarlight-crypto`: the host hands in what signs or verifies, and the
//! key. The cryptosuite signs with Ed25519 and nothing else, so no
//! algorithm is asked for.

use std::future::Future;

use lunarlight_crypto::{Algorithm, CryptoError, Signer, SigningKey, Verifier, VerifyingKey};

use super::{SIGNATURE_LENGTH, Shown, Unproved};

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

impl Shown {
    /// Whether the proof's signature is `key`'s, as `verifier` checks it.
    ///
    /// A signature that does not hold is `Ok(false)`. The key is the one
    /// the receiver found for the proof's
    /// [`method`](Shown::method).
    ///
    /// # Errors
    ///
    /// The verifier refuses the key or does not check Ed25519.
    pub fn verify(
        &self,
        verifier: &impl Verifier,
        key: VerifyingKey<'_>,
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        verifier.verify(Algorithm::Ed25519, key, self.message(), self.signature())
    }
}

#[cfg(test)]
mod tests;

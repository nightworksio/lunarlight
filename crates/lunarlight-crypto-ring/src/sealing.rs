//! Values sealed and opened with ring, in the form every implementation of
//! the port writes.

use std::future::{Future, ready};

use lunarlight_crypto::{CryptoError, NONCE_LENGTH, Sealer, Sealing, SharedKey, TAG_LENGTH};
use lunarlight_secret::Secret;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, Salt};
use ring::rand::SecureRandom as _;
use zeroize::Zeroizing;

use crate::Ring;

/// The AES-256-GCM key HKDF-SHA256 derives from `key` for `purpose`, with
/// no salt.
fn derived(key: &SharedKey, purpose: &str) -> Option<LessSafeKey> {
    let extracted = Salt::new(HKDF_SHA256, &[]).extract(key.secret().expose());
    let info = [purpose.as_bytes()];
    let okm = extracted.expand(&info, &AES_256_GCM).ok()?;
    Some(LessSafeKey::new(UnboundKey::from(okm)))
}

impl Ring {
    /// `plain` sealed under `key` as `sealing` says: a fresh nonce, the
    /// ciphertext and the tag, in one buffer of their size, which holds the
    /// plain text only until it is encrypted in place.
    fn sealed(&self, key: &SharedKey, sealing: Sealing<'_>, plain: &[u8]) -> Option<Vec<u8>> {
        let cipher = derived(key, sealing.purpose)?;
        let mut nonce = [0; NONCE_LENGTH];
        self.random.fill(&mut nonce).ok()?;
        let mut out = Zeroizing::new(Vec::with_capacity(NONCE_LENGTH + plain.len() + TAG_LENGTH));
        out.extend_from_slice(&nonce);
        out.extend_from_slice(plain);
        let tag = cipher
            .seal_in_place_separate_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(sealing.bound),
                out.get_mut(NONCE_LENGTH..)?,
            )
            .ok()?;
        out.extend_from_slice(tag.as_ref());
        Some(std::mem::take(&mut *out))
    }

    /// What `sealed` holds, sealed under `key` as `sealing` says, opened in
    /// a buffer that is moved into the secret it is answered as.
    fn opened(key: &SharedKey, sealing: Sealing<'_>, sealed: &[u8]) -> Option<Secret<Vec<u8>>> {
        let cipher = derived(key, sealing.purpose)?;
        let (nonce, held) = sealed.split_at_checked(NONCE_LENGTH)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let mut held = Zeroizing::new(held.to_vec());
        let length = cipher
            .open_in_place(nonce, Aad::from(sealing.bound), &mut held)
            .ok()?
            .len();
        held.truncate(length);
        Some(Secret::new(std::mem::take(&mut *held)))
    }
}

impl Sealer for Ring {
    fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(
            self.sealed(key, sealing, plain)
                .ok_or_else(|| CryptoError::Unsealable {
                    name: key.name().map(str::to_owned),
                }),
        )
    }

    fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(
            Self::opened(key, sealing, sealed).ok_or_else(|| CryptoError::Unsealed {
                name: key.name().map(str::to_owned),
            }),
        )
    }
}

#[cfg(test)]
mod tests;

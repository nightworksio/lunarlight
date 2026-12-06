//! Values sealed and opened in pure Rust, in the form every implementation
//! of the port writes.

use std::future::{Future, ready};

use aes_gcm::aead::inout::InOutBuf;
use aes_gcm::{AeadInOut as _, Aes256Gcm, KeyInit as _};
use hkdf::Hkdf;
use lunarlight_crypto::{CryptoError, NONCE_LENGTH, Sealer, Sealing, SharedKey, TAG_LENGTH};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::RustCrypto;

/// The bytes of an AES-256 key.
const KEY_LENGTH: usize = 32;

/// AES-256-GCM under the key HKDF-SHA256 derives from `key` for `purpose`,
/// with no salt. The derived bytes are zeroed once the cipher holds them,
/// and the cipher zeroes its own when it is dropped.
fn derived(key: &SharedKey, purpose: &str) -> Option<Aes256Gcm> {
    let mut bytes = Zeroizing::new([0; KEY_LENGTH]);
    Hkdf::<Sha256>::new(None, key.secret().expose())
        .expand(purpose.as_bytes(), bytes.as_mut_slice())
        .ok()?;
    Aes256Gcm::new_from_slice(bytes.as_slice()).ok()
}

/// What `sealed` holds, sealed under `key` as `sealing` says, opened in a
/// buffer that is moved into the secret it is answered as.
fn opened(key: &SharedKey, sealing: Sealing<'_>, sealed: &[u8]) -> Option<Secret<Vec<u8>>> {
    let (nonce, rest) = sealed.split_at_checked(NONCE_LENGTH)?;
    let (held, tag) = rest.split_at_checked(rest.len().checked_sub(TAG_LENGTH)?)?;
    let mut held = Zeroizing::new(held.to_vec());
    derived(key, sealing.purpose)?
        .decrypt_inout_detached(
            nonce.try_into().ok()?,
            sealing.bound,
            InOutBuf::from(held.as_mut_slice()),
            tag.try_into().ok()?,
        )
        .ok()?;
    Some(Secret::new(std::mem::take(&mut *held)))
}

impl<R: Random> RustCrypto<R> {
    /// `plain` sealed under `key` as `sealing` says: a fresh nonce, the
    /// ciphertext and the tag, in one buffer of their size, which holds the
    /// plain text only until it is encrypted in place.
    fn seal_in_place(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Option<Vec<u8>> {
        let mut nonce = [0; NONCE_LENGTH];
        self.random.fill(&mut nonce).ok()?;
        let mut out = Zeroizing::new(Vec::with_capacity(NONCE_LENGTH + plain.len() + TAG_LENGTH));
        out.extend_from_slice(&nonce);
        out.extend_from_slice(plain);
        let tag = derived(key, sealing.purpose)?
            .encrypt_inout_detached(
                &nonce.into(),
                sealing.bound,
                InOutBuf::from(out.get_mut(NONCE_LENGTH..)?),
            )
            .ok()?;
        out.extend_from_slice(&tag);
        Some(std::mem::take(&mut *out))
    }

    /// `plain` sealed under `key` as `sealing` says, as [`Sealer::seal`]
    /// answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Sealer::seal`]: where the source of random bytes has none for
    /// the nonce.
    pub fn sealed(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.seal_in_place(key, sealing, plain)
            .ok_or_else(|| CryptoError::Unsealable {
                name: key.name().map(str::to_owned),
            })
    }

    /// What `sealed` holds, sealed under `key` as `sealing` says, as
    /// [`Sealer::open`] answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`Sealer::open`].
    pub fn opened(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        opened(key, sealing, sealed).ok_or_else(|| CryptoError::Unsealed {
            name: key.name().map(str::to_owned),
        })
    }
}

impl<R: Random> Sealer for RustCrypto<R> {
    fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(self.sealed(key, sealing, plain))
    }

    fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(self.opened(key, sealing, sealed))
    }
}

#[cfg(test)]
mod tests;

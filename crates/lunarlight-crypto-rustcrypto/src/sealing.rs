//! Values sealed and opened in pure Rust, in the form every implementation
//! of the port writes, with AES-256-GCM or ChaCha20-Poly1305.

use std::future::{Future, ready};

use aes_gcm::aead::inout::InOutBuf;
use aes_gcm::aead::{Nonce, Tag};
use aes_gcm::{AeadInOut, Aes256Gcm, KeyInit};
use chacha20poly1305::ChaCha20Poly1305;
use hkdf::Hkdf;
use lunarlight_crypto::{
    Cipher, CryptoError, NONCE_LENGTH, Sealer, Sealing, SharedKey, TAG_LENGTH,
};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::RustCrypto;

/// The bytes of the key of either cipher.
const KEY_LENGTH: usize = 32;

/// The cipher `C` under the key HKDF-SHA256 derives from `key` for
/// `sealing`, with no salt and the sealing's info, which names the cipher
/// where it is not AES-256-GCM. The derived bytes are zeroed once the
/// cipher holds them, and the cipher zeroes its own when it is dropped.
fn derived<C: KeyInit>(key: &SharedKey, sealing: Sealing<'_>) -> Option<C> {
    let mut bytes = Zeroizing::new([0; KEY_LENGTH]);
    Hkdf::<Sha256>::new(None, key.secret().expose())
        .expand_multi_info(&sealing.info(), bytes.as_mut_slice())
        .ok()?;
    C::new_from_slice(bytes.as_slice()).ok()
}

/// What `sealed` holds, sealed with `C` under `key` as `sealing` says,
/// opened in a buffer that is moved into the secret it is answered as.
fn opened_with<C: AeadInOut + KeyInit>(
    key: &SharedKey,
    sealing: Sealing<'_>,
    sealed: &[u8],
) -> Option<Secret<Vec<u8>>> {
    let (nonce, rest) = sealed.split_at_checked(NONCE_LENGTH)?;
    let (held, tag) = rest.split_at_checked(rest.len().checked_sub(TAG_LENGTH)?)?;
    let nonce: &Nonce<C> = nonce.try_into().ok()?;
    let tag: &Tag<C> = tag.try_into().ok()?;
    let mut held = Zeroizing::new(held.to_vec());
    derived::<C>(key, sealing)?
        .decrypt_inout_detached(
            nonce,
            sealing.bound,
            InOutBuf::from(held.as_mut_slice()),
            tag,
        )
        .ok()?;
    Some(Secret::new(std::mem::take(&mut *held)))
}

/// What `sealed` holds, opened with the cipher `sealing` names.
fn opened(key: &SharedKey, sealing: Sealing<'_>, sealed: &[u8]) -> Option<Secret<Vec<u8>>> {
    match sealing.cipher {
        Cipher::Aes256Gcm => opened_with::<Aes256Gcm>(key, sealing, sealed),
        Cipher::ChaCha20Poly1305 => opened_with::<ChaCha20Poly1305>(key, sealing, sealed),
    }
}

/// `plain` sealed with `C` under `key` as `sealing` says, with `nonce`: the
/// nonce, the ciphertext and the tag, in one buffer of their size, which
/// holds the plain text only until it is encrypted in place.
fn sealed_with<C: AeadInOut + KeyInit>(
    key: &SharedKey,
    sealing: Sealing<'_>,
    nonce: &[u8; NONCE_LENGTH],
    plain: &[u8],
) -> Option<Vec<u8>> {
    let cipher = derived::<C>(key, sealing)?;
    let drawn: &Nonce<C> = nonce.as_slice().try_into().ok()?;
    let mut out = Zeroizing::new(Vec::with_capacity(NONCE_LENGTH + plain.len() + TAG_LENGTH));
    out.extend_from_slice(nonce);
    out.extend_from_slice(plain);
    let tag = cipher
        .encrypt_inout_detached(
            drawn,
            sealing.bound,
            InOutBuf::from(out.get_mut(NONCE_LENGTH..)?),
        )
        .ok()?;
    out.extend_from_slice(&tag);
    Some(std::mem::take(&mut *out))
}

impl<R: Random> RustCrypto<R> {
    /// `plain` sealed under `key` as `sealing` says, with a fresh nonce,
    /// with the cipher it names.
    fn seal_in_place(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Option<Vec<u8>> {
        let mut nonce = [0; NONCE_LENGTH];
        self.random.fill(&mut nonce).ok()?;
        match sealing.cipher {
            Cipher::Aes256Gcm => sealed_with::<Aes256Gcm>(key, sealing, &nonce, plain),
            Cipher::ChaCha20Poly1305 => {
                sealed_with::<ChaCha20Poly1305>(key, sealing, &nonce, plain)
            }
        }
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

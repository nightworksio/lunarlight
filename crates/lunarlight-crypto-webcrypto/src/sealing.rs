//! Values sealed and opened as the `Sealer` port writes them: AES-256-GCM
//! with WebCrypto, under the key its HKDF-SHA256 derives, and
//! ChaCha20-Poly1305, which WebCrypto does not have, in Rust.

use std::future::Future;

use js_sys::Uint8Array;
use lunarlight_crypto::{
    Cipher, CryptoError, NONCE_LENGTH, SEALED_SALT_LENGTH, Sealer, Sealing, SharedKey, TAG_LENGTH,
};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;

use crate::WebCrypto;
use crate::subtle::{Subtle, Thrown, object};

/// The bits of a tag, as WebCrypto asks for its length.
const TAG_BITS: usize = TAG_LENGTH.saturating_mul(8);

/// The bytes drawn for a value: its salt, then its nonce.
const DRAWN: usize = SEALED_SALT_LENGTH.saturating_add(NONCE_LENGTH);

/// The AES-256-GCM key HKDF-SHA256 derives from `key` with the value's
/// `salt` and the sealing's info, for `usage`. An empty salt is the salt of
/// zeros RFC 5869 takes where none is given. WebCrypto keeps the derived
/// key, which no script reads.
async fn aes_key(
    subtle: &Subtle,
    key: &SharedKey,
    (sealing, salt): (Sealing<'_>, &[u8]),
    usage: &str,
) -> Result<JsValue, Thrown> {
    let info = sealing.info().concat();
    let aes = object(&[("name", "AES-GCM".into()), ("length", 256_u32.into())]);
    subtle
        .hkdf_key(key.secret().expose(), (salt, &info), &aes, &[usage])
        .await
}

/// AES-GCM under `nonce`, bound to `bound`, with a tag of [`TAG_LENGTH`]
/// bytes.
fn gcm(nonce: &[u8], bound: &[u8]) -> JsValue {
    object(&[
        ("name", "AES-GCM".into()),
        ("iv", Uint8Array::from(nonce).into()),
        ("additionalData", Uint8Array::from(bound).into()),
        ("tagLength", TAG_BITS.into()),
    ])
}

/// The refusal of a value that does not open under `key`, whichever part of
/// it did not hold and in whichever form it was read.
fn unsealed(key: &SharedKey) -> CryptoError {
    CryptoError::Unsealed {
        name: key.name().map(str::to_owned),
    }
}

/// What `sealed`, a nonce, a ciphertext and a tag, holds, sealed with
/// AES-256-GCM under the key `key` derives with the salt as the sealing
/// says; nothing where it is too short, its tag does not hold, or the host
/// has no WebCrypto.
async fn aes_opened(
    key: &SharedKey,
    (sealing, salt): (Sealing<'_>, &[u8]),
    sealed: &[u8],
) -> Option<Secret<Vec<u8>>> {
    let (nonce, body) = sealed.split_at_checked(NONCE_LENGTH)?;
    if body.len() < TAG_LENGTH {
        return None;
    }
    let subtle = Subtle::of_host()?;
    let made = aes_key(&subtle, key, (sealing, salt), "decrypt")
        .await
        .ok()?;
    let mut plain = subtle
        .decrypted(&gcm(nonce, sealing.bound), &made, body)
        .await
        .ok()?;
    Some(Secret::new(std::mem::take(&mut *plain)))
}

impl<R: Random> WebCrypto<R> {
    /// `plain` sealed under `key` as `sealing` says, as [`Sealer::seal`]
    /// answers it: a salt and a nonce drawn for it, then what WebCrypto
    /// encrypts, which is the ciphertext and the tag.
    async fn sealed(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if sealing.cipher == Cipher::ChaCha20Poly1305 {
            return self.rest.sealed(key, sealing, plain);
        }
        let unsealable = || CryptoError::Unsealable {
            name: key.name().map(str::to_owned),
        };
        let mut drawn = [0; DRAWN];
        self.random().fill(&mut drawn).map_err(|_| unsealable())?;
        let (salt, nonce) = drawn.split_at(SEALED_SALT_LENGTH);
        let subtle = Subtle::of_host().ok_or_else(unsealable)?;
        let made = aes_key(&subtle, key, (sealing, salt), "encrypt")
            .await
            .map_err(|_| unsealable())?;
        let body = subtle
            .encrypted(&gcm(nonce, sealing.bound), &made, plain)
            .await
            .map_err(|_| unsealable())?;
        Ok([drawn.as_slice(), &body].concat())
    }

    /// What `sealed` holds, sealed under `key` as `sealing` says, as
    /// [`Sealer::open`] answers it: what is too short to be a salt, a nonce
    /// and a tag, or whose tag does not hold, does not open.
    async fn opened(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        if sealing.cipher == Cipher::ChaCha20Poly1305 {
            return self.rest.opened(key, sealing, sealed);
        }
        let opened = match sealed.split_at_checked(SEALED_SALT_LENGTH) {
            Some((salt, rest)) => aes_opened(key, (sealing, salt), rest).await,
            None => None,
        };
        opened.ok_or_else(|| unsealed(key))
    }

    /// What `sealed` holds, sealed under `key` as `sealing` says in the
    /// earlier form, which has no salt, as [`Sealer::open_earlier`] answers
    /// it. [`opened`](Self::opened) asks for none.
    async fn opened_earlier(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        if sealing.cipher == Cipher::ChaCha20Poly1305 {
            return self.rest.opened_earlier(key, sealing, sealed);
        }
        aes_opened(key, (sealing, &[]), sealed)
            .await
            .ok_or_else(|| unsealed(key))
    }
}

impl<R: Random> Sealer for WebCrypto<R> {
    fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        SendWrapper::new(self.sealed(key, sealing, plain))
    }

    fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        SendWrapper::new(self.opened(key, sealing, sealed))
    }

    fn open_earlier(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        SendWrapper::new(self.opened_earlier(key, sealing, sealed))
    }
}

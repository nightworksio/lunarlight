//! Bodies sealed in RFC 8188's `aes128gcm` content coding, and Web Push's
//! messages in it as RFC 8291 has them, with WebCrypto's ECDH, HKDF and
//! AES-128-GCM, byte for byte as every implementation of the port writes
//! them.
//!
//! A push message's keying material is HKDF-SHA256 of the secret a key
//! pair made for the message agrees with the browser's key, under the
//! browser's `auth` secret, with the info `WebPush: info`, a zero byte and
//! the two public keys. A body's content key and first nonce are derived
//! from its keying material under its salt, and each record is AES-128-GCM
//! of its part of the body and its delimiter, under that nonce with the
//! record's number put into its last bytes by exclusive or.
//!
//! The public point of the message key, and of the browser's key that
//! opens a message, is worked out in Rust, as `agreement` says why.

use std::future::Future;

use js_sys::Uint8Array;
use lunarlight_crypto::{
    AgreementPrivateKey, AgreementPublicKey, AuthSecret, Coded, Coding, CryptoError,
    MOST_PUSH_BYTES, PUSH_RECORD_SIZE, PushSealer, RECORD_NONCE_LENGTH, RECORD_TAG_LENGTH,
    SALT_LENGTH, SharedKey, Subscription, record_nonce, record_text,
};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;
use zeroize::Zeroizing;

use crate::WebCrypto;
use crate::agreement::{agreed, private_key, public_key};
use crate::checks::{drawn_salt, drawn_scalar, is_scalar};
use crate::subtle::{Subtle, object};

/// The info the content key is derived with.
const KEY_INFO: &[u8] = b"Content-Encoding: aes128gcm\0";

/// The info the nonce is derived with.
const NONCE_INFO: &[u8] = b"Content-Encoding: nonce\0";

/// The start of the info a push message's keying material is derived with.
const PUSH_INFO: &[u8] = b"WebPush: info\0";

/// The bytes of a push message's keying material.
const PUSH_KEYING_BYTES: u32 = 32;

/// The content key a body's records are sealed under, which WebCrypto
/// keeps, and the nonce of its first record.
struct Keys {
    /// AES-128-GCM's key, inside WebCrypto.
    key: JsValue,
    /// The nonce of the first record.
    nonce: [u8; RECORD_NONCE_LENGTH],
}

impl Keys {
    /// The keys HKDF-SHA256 derives from `keying` under `salt`.
    async fn derived(subtle: &Subtle, keying: &[u8], salt: &[u8]) -> Option<Self> {
        let aes = object(&[("name", "AES-GCM".into()), ("length", 128_u32.into())]);
        let uses = ["encrypt", "decrypt"];
        let key = subtle
            .hkdf_key(keying, (salt, KEY_INFO), &aes, &uses)
            .await
            .ok()?;
        let length = u32::try_from(RECORD_NONCE_LENGTH).ok()?;
        let derived = subtle
            .hkdf_bytes(keying, (salt, NONCE_INFO), length)
            .await
            .ok()?;
        let nonce = <[u8; RECORD_NONCE_LENGTH]>::try_from(derived.as_slice()).ok()?;
        Some(Self { key, nonce })
    }

    /// AES-128-GCM as record `number` is sealed with it: under its nonce,
    /// as `record_nonce` works it out, and no associated data.
    fn record(&self, number: usize) -> JsValue {
        let nonce = record_nonce(&self.nonce, number);
        object(&[
            ("name", "AES-GCM".into()),
            ("iv", Uint8Array::from(nonce.as_slice()).into()),
            ("tagLength", RECORD_TAG_LENGTH.saturating_mul(8).into()),
        ])
    }
}

/// `plain` coded under `keys` with `salt` as `coding` says, as
/// `Coding::framed` frames it, each record sealed by WebCrypto in turn.
/// Nothing where it is not framed or WebCrypto seals nothing.
async fn coded(
    subtle: &Subtle,
    keys: &Keys,
    salt: &[u8; SALT_LENGTH],
    coding: Coding<'_>,
    (plain, padding): (&[u8], usize),
) -> Option<Vec<u8>> {
    let (mut out, records) = coding.framed(salt, plain, padding)?.into_parts();
    for (number, record) in records.iter().enumerate() {
        let sealed = subtle
            .encrypted(&keys.record(number), &keys.key, record)
            .await;
        out.extend(sealed.ok()?);
    }
    Some(out)
}

/// What the records of `coded` hold under `keys`: nothing where there is
/// no record, a tag does not hold, or a record ends in no delimiter or the
/// wrong one. A record shorter than its tag WebCrypto refuses.
async fn opened(subtle: &Subtle, keys: &Keys, coded: &Coded<'_>) -> Option<Secret<Vec<u8>>> {
    let records = coded.sealed_records()?;
    let last = records.len().checked_sub(1)?;
    let mut plain = Zeroizing::new(Vec::with_capacity(coded.records.len()));
    for (number, record) in records.into_iter().enumerate() {
        let text = subtle
            .decrypted(&keys.record(number), &keys.key, record)
            .await
            .ok()?;
        plain.extend_from_slice(record_text(&text, number == last)?);
    }
    Some(Secret::new(std::mem::take(&mut *plain)))
}

/// The keying material of a push message between the browser's key
/// `browser` and the message key `message`, from the secret they agree and
/// the browser's `auth` secret.
async fn push_keying(
    subtle: &Subtle,
    auth: &AuthSecret,
    secret: &[u8],
    (browser, message): (&AgreementPublicKey, &AgreementPublicKey),
) -> Option<Zeroizing<Vec<u8>>> {
    let info = [
        PUSH_INFO,
        browser.as_bytes().as_slice(),
        message.as_bytes().as_slice(),
    ]
    .concat();
    let salt = auth.secret().expose().as_slice();
    subtle
        .hkdf_bytes(secret, (salt, &info), PUSH_KEYING_BYTES)
        .await
        .ok()
}

/// What the push message `sealed` holds for the browser whose private key
/// WebCrypto holds as `ours`, whose public half is `browser` and whose
/// `auth` secret is `auth`: nothing where it is not a coded body, its key
/// id is not a point on the curve, or it does not open.
async fn push_opened(
    subtle: &Subtle,
    (ours, browser): (&JsValue, &AgreementPublicKey),
    auth: &AuthSecret,
    sealed: &[u8],
) -> Option<Secret<Vec<u8>>> {
    let coded = Coded::read(sealed)?;
    let message = AgreementPublicKey::new(coded.coding.key_id).ok()?;
    let theirs = public_key(subtle, &message).await.ok()?;
    let secret = agreed(subtle, ours, &theirs).await.ok()?;
    let keying = push_keying(subtle, auth, &secret, (browser, &message)).await?;
    let keys = Keys::derived(subtle, &keying, &coded.salt).await?;
    opened(subtle, &keys, &coded).await
}

impl<R: Random> WebCrypto<R> {
    /// `plain` sealed as a push message for `to`, as
    /// [`PushSealer::seal_push`] answers it. The browser's key is checked
    /// first; then the message key's private scalar is drawn, then the 16
    /// bytes of the salt.
    async fn sealed_push(
        &self,
        to: &Subscription,
        plain: &[u8],
        padding: usize,
    ) -> Result<Vec<u8>, CryptoError> {
        if plain
            .len()
            .checked_add(padding)
            .is_none_or(|length| length > MOST_PUSH_BYTES)
        {
            return Err(CryptoError::TooLong {
                limit: MOST_PUSH_BYTES,
            });
        }
        let unsealable = || CryptoError::Unsealable {
            name: to.auth().name().map(str::to_owned),
        };
        let subtle = Subtle::of_host().ok_or_else(unsealable)?;
        let browser = public_key(&subtle, to.public())
            .await
            .map_err(|_| CryptoError::Refused { name: None })?;
        let scalar = drawn_scalar(self.random()).ok_or_else(unsealable)?;
        let salt = drawn_salt(self.random()).ok_or_else(unsealable)?;
        let ours = private_key(&subtle, &scalar)
            .await
            .map_err(|_| unsealable())?;
        let message_key =
            AgreementPrivateKey::new(&Secret::new(scalar.to_vec())).map_err(|_| unsealable())?;
        let message = self
            .rest
            .agreement_public_half(&message_key)
            .map_err(|_| unsealable())?;
        let secret = agreed(&subtle, &ours, &browser)
            .await
            .map_err(|_| unsealable())?;
        let keying = push_keying(&subtle, to.auth(), &secret, (to.public(), &message))
            .await
            .ok_or_else(unsealable)?;
        let keys = Keys::derived(&subtle, &keying, &salt)
            .await
            .ok_or_else(unsealable)?;
        let coding = Coding::new(PUSH_RECORD_SIZE, message.as_bytes());
        coded(&subtle, &keys, &salt, coding, (plain, padding))
            .await
            .ok_or_else(unsealable)
    }

    /// `plain` coded under `key` as `coding` says, as
    /// [`PushSealer::seal_coded`] answers it. A coding the header cannot
    /// write is refused before the 16 bytes of the salt are drawn.
    async fn sealed_coded(
        &self,
        key: &SharedKey,
        coding: Coding<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if !coding.writable() {
            return Err(CryptoError::Uncodable);
        }
        let unsealable = || CryptoError::Unsealable {
            name: key.name().map(str::to_owned),
        };
        let salt = drawn_salt(self.random()).ok_or_else(unsealable)?;
        let subtle = Subtle::of_host().ok_or_else(unsealable)?;
        let keys = Keys::derived(&subtle, key.secret().expose(), &salt)
            .await
            .ok_or_else(unsealable)?;
        coded(&subtle, &keys, &salt, coding, (plain, 0))
            .await
            .ok_or_else(unsealable)
    }
}

/// Opening draws nothing, so an implementation made with no source of
/// random bytes opens both.
impl<R> WebCrypto<R> {
    /// What the push message `sealed` holds, as [`PushSealer::open_push`]
    /// answers it. A key that is not a scalar of the curve is refused
    /// before the message is read.
    async fn opened_push(
        &self,
        key: &AgreementPrivateKey,
        auth: &AuthSecret,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        let name = || key.name().map(str::to_owned);
        let refused = || CryptoError::Refused { name: name() };
        let unsealed = || CryptoError::Unsealed { name: name() };
        let scalar = key.secret().expose();
        if !is_scalar(scalar) {
            return Err(refused());
        }
        let subtle = Subtle::of_host().ok_or_else(unsealed)?;
        let browser = self.rest.agreement_public_half(key)?;
        let ours = private_key(&subtle, scalar).await.map_err(|_| refused())?;
        push_opened(&subtle, (&ours, &browser), auth, sealed)
            .await
            .ok_or_else(unsealed)
    }

    /// What the coded body `sealed` holds, as [`PushSealer::open_coded`]
    /// answers it.
    async fn opened_coded(
        &self,
        key: &SharedKey,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        let unsealed = || CryptoError::Unsealed {
            name: key.name().map(str::to_owned),
        };
        let subtle = Subtle::of_host().ok_or_else(unsealed)?;
        let coded = Coded::read(sealed).ok_or_else(unsealed)?;
        let keys = Keys::derived(&subtle, key.secret().expose(), &coded.salt)
            .await
            .ok_or_else(unsealed)?;
        opened(&subtle, &keys, &coded).await.ok_or_else(unsealed)
    }
}

impl<R: Random> PushSealer for WebCrypto<R> {
    fn seal_push(
        &self,
        to: &Subscription,
        plain: &[u8],
        padding: usize,
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        SendWrapper::new(self.sealed_push(to, plain, padding))
    }

    fn open_push(
        &self,
        key: &AgreementPrivateKey,
        auth: &AuthSecret,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        SendWrapper::new(self.opened_push(key, auth, sealed))
    }

    fn seal_coded(
        &self,
        key: &SharedKey,
        coding: Coding<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        SendWrapper::new(self.sealed_coded(key, coding, plain))
    }

    fn open_coded(
        &self,
        key: &SharedKey,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        SendWrapper::new(self.opened_coded(key, sealed))
    }
}

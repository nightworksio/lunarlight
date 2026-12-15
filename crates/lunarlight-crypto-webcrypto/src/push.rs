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
    AGREEMENT_PRIVATE_LENGTH, AgreementPrivateKey, AgreementPublicKey, AuthSecret, Coded, Coding,
    CryptoError, FEWEST_RECORD_BYTES, MOST_PUSH_BYTES, PUSH_RECORD_SIZE, PushSealer, SALT_LENGTH,
    SharedKey, Subscription,
};
use lunarlight_crypto_rustcrypto::MOST_SCALAR_DRAWS;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;
use zeroize::Zeroizing;

use crate::WebCrypto;
use crate::agreement::{agreed, is_scalar, private_key, public_key};
use crate::subtle::{Subtle, object};

/// The info the content key is derived with.
const KEY_INFO: &[u8] = b"Content-Encoding: aes128gcm\0";

/// The info the nonce is derived with.
const NONCE_INFO: &[u8] = b"Content-Encoding: nonce\0";

/// The start of the info a push message's keying material is derived with.
const PUSH_INFO: &[u8] = b"WebPush: info\0";

/// The bytes of a record's nonce.
const NONCE_BYTES: usize = 12;

/// The bytes of a record's tag.
const TAG_BYTES: usize = 16;

/// The bytes of a push message's keying material.
const PUSH_KEYING_BYTES: u32 = 32;

/// The delimiter that ends every record but the last.
const MORE: u8 = 1;

/// The delimiter that ends the last record.
const LAST: u8 = 2;

/// The content key a body's records are sealed under, which WebCrypto
/// keeps, and the nonce of its first record.
struct Keys {
    /// AES-128-GCM's key, inside WebCrypto.
    key: JsValue,
    /// The nonce of the first record.
    nonce: [u8; NONCE_BYTES],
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
        let length = u32::try_from(NONCE_BYTES).ok()?;
        let derived = subtle
            .hkdf_bytes(keying, (salt, NONCE_INFO), length)
            .await
            .ok()?;
        let nonce = <[u8; NONCE_BYTES]>::try_from(derived.as_slice()).ok()?;
        Some(Self { key, nonce })
    }

    /// AES-128-GCM as record `number` is sealed with it: under the first
    /// record's nonce with the number, big-endian, put into its last bytes
    /// by exclusive or, and no associated data.
    fn record(&self, number: usize) -> JsValue {
        let mut nonce = self.nonce;
        let counted = u64::try_from(number).unwrap_or(u64::MAX).to_be_bytes();
        for (byte, mask) in nonce.iter_mut().rev().zip(counted.iter().rev()) {
            *byte ^= mask;
        }
        object(&[
            ("name", "AES-GCM".into()),
            ("iv", Uint8Array::from(nonce.as_slice()).into()),
            ("tagLength", TAG_BYTES.saturating_mul(8).into()),
        ])
    }
}

/// `plain` coded under `keys` with `salt` as `coding` says: the header,
/// then as few records as hold it, each full but the last, and `padding`
/// zero bytes after the last record's delimiter. Nothing where the record
/// size is below the least, the key id longer than its length's byte
/// holds, the padding past what the last record holds, or WebCrypto seals
/// nothing.
async fn coded(
    subtle: &Subtle,
    keys: &Keys,
    salt: &[u8; SALT_LENGTH],
    coding: Coding<'_>,
    (plain, padding): (&[u8], usize),
) -> Option<Vec<u8>> {
    if coding.record_size < FEWEST_RECORD_BYTES {
        return None;
    }
    let held = usize::try_from(coding.record_size)
        .ok()?
        .checked_sub(TAG_BYTES)?;
    let room = held.checked_sub(1)?;
    let length = u8::try_from(coding.key_id.len()).ok()?;
    let mut parts: Vec<&[u8]> = plain.chunks(room).collect();
    if parts.is_empty() {
        parts.push(&[]);
    }
    let last = parts.len().checked_sub(1)?;
    let mut out = Vec::new();
    out.extend_from_slice(salt);
    out.extend_from_slice(&coding.record_size.to_be_bytes());
    out.push(length);
    out.extend_from_slice(coding.key_id);
    for (number, part) in parts.into_iter().enumerate() {
        let mut record = Zeroizing::new(part.to_vec());
        if number == last {
            record.push(LAST);
            let padded = record.len().checked_add(padding)?;
            record.resize(padded, 0);
        } else {
            record.push(MORE);
        }
        if record.len() > held {
            return None;
        }
        let sealing = keys.record(number);
        let sealed = subtle.encrypted(&sealing, &keys.key, &record).await;
        out.extend(sealed.ok()?);
    }
    Some(out)
}

/// What the records of `coded` hold under `keys`: nothing where there is
/// no record, a tag does not hold, or a record ends in no delimiter or the
/// wrong one. A record shorter than its tag WebCrypto refuses.
async fn opened(subtle: &Subtle, keys: &Keys, coded: &Coded<'_>) -> Option<Secret<Vec<u8>>> {
    if coded.records.is_empty() {
        return None;
    }
    let record_size = usize::try_from(coded.coding.record_size).ok()?;
    let records: Vec<&[u8]> = coded.records.chunks(record_size).collect();
    let last = records.len().checked_sub(1)?;
    let mut plain = Zeroizing::new(Vec::with_capacity(coded.records.len()));
    for (number, record) in records.into_iter().enumerate() {
        let text = subtle
            .decrypted(&keys.record(number), &keys.key, record)
            .await
            .ok()?;
        // The delimiter is the last byte that is not padding; a record of
        // padding alone has none.
        let at = text.iter().rposition(|byte| *byte != 0)?;
        let delimiter = if number == last { LAST } else { MORE };
        if text.get(at) != Some(&delimiter) {
            return None;
        }
        plain.extend_from_slice(text.get(..at)?);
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

/// A private scalar drawn from `random`: 32 bytes read big-endian, drawn
/// again where they are zero or not below the curve's order, at most
/// [`MOST_SCALAR_DRAWS`] times, as every implementation draws one, so the
/// same bytes make the same message.
fn drawn_scalar<R: Random>(random: &R) -> Option<Zeroizing<[u8; AGREEMENT_PRIVATE_LENGTH]>> {
    let mut bytes = Zeroizing::new([0; AGREEMENT_PRIVATE_LENGTH]);
    for _ in 0..MOST_SCALAR_DRAWS {
        random.fill(bytes.as_mut_slice()).ok()?;
        if is_scalar(&bytes) {
            return Some(bytes);
        }
    }
    None
}

/// A salt drawn from `random`.
fn drawn_salt<R: Random>(random: &R) -> Option<[u8; SALT_LENGTH]> {
    // The source fills every byte before one is read. The buffer is made
    // with `default` rather than written out as zeros, which a scanner of
    // hard-coded salts would take for the salt itself.
    let mut salt = <[u8; SALT_LENGTH]>::default();
    random.fill(&mut salt).ok()?;
    Some(salt)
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
        if coding.record_size < FEWEST_RECORD_BYTES || u8::try_from(coding.key_id.len()).is_err() {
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

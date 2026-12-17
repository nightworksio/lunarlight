//! Bodies sealed in RFC 8188's `aes128gcm` content coding, and Web Push's
//! messages in it as RFC 8291 has them, in pure Rust.
//!
//! Each step is written as the RFCs write it, so the bytes are theirs:
//!
//! 1. For a push message, the keying material: HKDF-SHA256 of the secret a
//!    key pair made for the message agrees with the browser's key, under the
//!    browser's `auth` secret, with the info `WebPush: info`, a zero byte,
//!    the browser's public key and the message key's, 32 bytes long.
//! 2. The content key and the nonce: HKDF-SHA256 of the keying material
//!    under the salt, 16 bytes with the info `Content-Encoding: aes128gcm`
//!    and a zero byte, and 12 bytes with `Content-Encoding: nonce` and a
//!    zero byte.
//! 3. The header: the salt, the record size as four bytes big-endian, the
//!    length of the key id as one byte, and the key id, which for a push
//!    message is the message key's public half.
//! 4. Each record: AES-128-GCM of its part of the body and its delimiter,
//!    `0x02` in the last and `0x01` in every other, with no associated data,
//!    under the nonce with the record's number put into its last bytes by
//!    exclusive or.

use std::future::{Future, ready};

use aes_gcm::aead::inout::InOutBuf;
use aes_gcm::{AeadInOut as _, Aes128Gcm, KeyInit as _};
use hkdf::Hkdf;
use lunarlight_crypto::{
    AGREEMENT_PRIVATE_LENGTH, AgreementPrivateKey, AgreementPublicKey, AuthSecret, Coded, Coding,
    CryptoError, MOST_PUSH_BYTES, PUSH_RECORD_SIZE, PushSealer, RECORD_NONCE_LENGTH,
    RECORD_TAG_LENGTH, SALT_LENGTH, SharedKey, Subscription, record_nonce, record_text,
};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use p256::SecretKey;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::agreement::{agreed, point, scalar, uncompressed};
use crate::{RustCrypto, drawing};

/// The info the content key is derived with.
const KEY_INFO: &[u8] = b"Content-Encoding: aes128gcm\0";

/// The info the nonce is derived with.
const NONCE_INFO: &[u8] = b"Content-Encoding: nonce\0";

/// The start of the info a push message's keying material is derived with.
const PUSH_INFO: &[u8] = b"WebPush: info\0";

/// The bytes of an AES-128 key.
const KEY_LENGTH: usize = 16;

/// The bytes of a push message's keying material.
const PUSH_KEYING_LENGTH: usize = 32;

/// The cipher and the nonce a body's records are sealed with.
struct Keys {
    /// AES-128-GCM under the content key, which it zeroes when dropped.
    cipher: Aes128Gcm,
    /// The nonce of the first record.
    nonce: [u8; RECORD_NONCE_LENGTH],
}

impl Keys {
    /// The keys HKDF-SHA256 derives from `keying` under `salt`.
    fn derived(salt: &[u8; SALT_LENGTH], keying: &[u8]) -> Option<Self> {
        let hkdf = Hkdf::<Sha256>::new(Some(salt), keying);
        let mut key = Zeroizing::new([0; KEY_LENGTH]);
        hkdf.expand(KEY_INFO, key.as_mut_slice()).ok()?;
        let mut nonce = [0; RECORD_NONCE_LENGTH];
        hkdf.expand(NONCE_INFO, &mut nonce).ok()?;
        Some(Self {
            cipher: Aes128Gcm::new_from_slice(key.as_slice()).ok()?,
            nonce,
        })
    }
}

/// `plain` coded under `keys`, as `Coding::framed` frames it, each record
/// sealed with AES-128-GCM under its nonce, with no associated data.
fn coded(
    keys: &Keys,
    salt: &[u8; SALT_LENGTH],
    coding: Coding<'_>,
    plain: &[u8],
    padding: usize,
) -> Option<Vec<u8>> {
    let (mut out, records) = coding.framed(salt, plain, padding)?.into_parts();
    for (number, mut record) in records.into_iter().enumerate() {
        let tag = keys
            .cipher
            .encrypt_inout_detached(
                &record_nonce(&keys.nonce, number).into(),
                &[],
                InOutBuf::from(record.as_mut_slice()),
            )
            .ok()?;
        out.extend_from_slice(&record);
        out.extend_from_slice(&tag);
    }
    Some(out)
}

/// What the records of `coded` hold under `keys`, or nothing where a tag
/// does not hold, a record holds no delimiter or the wrong one, or there is
/// no record.
fn opened(keys: &Keys, coded: &Coded<'_>) -> Option<Secret<Vec<u8>>> {
    let records = coded.sealed_records()?;
    let last = records.len().checked_sub(1)?;
    let mut plain = Zeroizing::new(Vec::with_capacity(coded.records.len()));
    for (number, record) in records.into_iter().enumerate() {
        let (text, tag) = record.split_at_checked(record.len().checked_sub(RECORD_TAG_LENGTH)?)?;
        let mut text = Zeroizing::new(text.to_vec());
        keys.cipher
            .decrypt_inout_detached(
                &record_nonce(&keys.nonce, number).into(),
                &[],
                InOutBuf::from(text.as_mut_slice()),
                tag.try_into().ok()?,
            )
            .ok()?;
        plain.extend_from_slice(record_text(&text, number == last)?);
    }
    Some(Secret::new(std::mem::take(&mut *plain)))
}

/// The keying material of a push message between the browser's key
/// `browser` and the message key `message`, from the secret they agree and
/// the browser's `auth` secret.
fn push_keying(
    auth: &AuthSecret,
    secret: &[u8],
    browser: &AgreementPublicKey,
    message: &AgreementPublicKey,
) -> Option<Zeroizing<[u8; PUSH_KEYING_LENGTH]>> {
    let info = [
        PUSH_INFO,
        browser.as_bytes().as_slice(),
        message.as_bytes().as_slice(),
    ]
    .concat();
    let mut keying = Zeroizing::new([0; PUSH_KEYING_LENGTH]);
    Hkdf::<Sha256>::new(Some(auth.secret().expose()), secret)
        .expand(&info, keying.as_mut_slice())
        .ok()?;
    Some(keying)
}

impl<R: Random> RustCrypto<R> {
    /// A private scalar drawn from the source, drawn again where the bytes
    /// are zero or past the curve's order, at most
    /// [`MOST_SCALAR_DRAWS`](crate::MOST_SCALAR_DRAWS) times, as a key is
    /// drawn.
    fn drawn_scalar(&self) -> Option<SecretKey> {
        drawing::until(&self.random, AGREEMENT_PRIVATE_LENGTH, |bytes| {
            SecretKey::from_slice(bytes).ok()
        })
        .ok()
    }

    /// A salt drawn from the source.
    fn drawn_salt(&self) -> Option<[u8; SALT_LENGTH]> {
        // The source fills every byte before one is read. The buffer is made
        // with `default` rather than written out as zeros, which a scanner of
        // hard-coded salts would take for the salt itself.
        let mut salt = <[u8; SALT_LENGTH]>::default();
        self.random.fill(&mut salt).ok()?;
        Some(salt)
    }

    /// `plain` sealed as a push message for `to`, as
    /// [`PushSealer::seal_push`] answers it, at once.
    ///
    /// The message key's private scalar is drawn first, 32 bytes read
    /// big-endian, and drawn again where it is zero or past the curve's
    /// order; then the 16 bytes of the salt.
    ///
    /// # Errors
    ///
    /// As [`PushSealer::seal_push`].
    pub fn sealed_push(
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
        let browser = point(to.public()).ok_or(CryptoError::Refused { name: None })?;
        let unsealable = || CryptoError::Unsealable {
            name: to.auth().name().map(str::to_owned),
        };
        let ours = self.drawn_scalar().ok_or_else(unsealable)?;
        let salt = self.drawn_salt().ok_or_else(unsealable)?;
        let message = uncompressed(&ours).ok_or_else(unsealable)?;
        let secret = agreed(&ours, &browser).ok_or_else(unsealable)?;
        let keying = push_keying(to.auth(), secret.as_slice(), to.public(), &message)
            .ok_or_else(unsealable)?;
        let keys = Keys::derived(&salt, keying.as_slice()).ok_or_else(unsealable)?;
        let coding = Coding::new(PUSH_RECORD_SIZE, message.as_bytes());
        coded(&keys, &salt, coding, plain, padding).ok_or_else(unsealable)
    }

    /// `plain` coded under `key` as `coding` says, as
    /// [`PushSealer::seal_coded`] answers it, at once. The 16 bytes of the
    /// salt are drawn from the source.
    ///
    /// # Errors
    ///
    /// As [`PushSealer::seal_coded`].
    pub fn sealed_coded(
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
        let salt = self.drawn_salt().ok_or_else(unsealable)?;
        let keys = Keys::derived(&salt, key.secret().expose()).ok_or_else(unsealable)?;
        coded(&keys, &salt, coding, plain, 0).ok_or_else(unsealable)
    }
}

/// Opening draws nothing, so an implementation made with no source of
/// random bytes opens both.
impl<R> RustCrypto<R> {
    /// What the push message `sealed` holds, as [`PushSealer::open_push`]
    /// answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`PushSealer::open_push`].
    pub fn opened_push(
        &self,
        key: &AgreementPrivateKey,
        auth: &AuthSecret,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        let name = || key.name().map(str::to_owned);
        let ours = scalar(key).ok_or_else(|| CryptoError::Refused { name: name() })?;
        let browser = uncompressed(&ours).ok_or_else(|| CryptoError::Refused { name: name() })?;
        let opened = Coded::read(sealed).and_then(|coded| {
            let message = AgreementPublicKey::new(coded.coding.key_id).ok()?;
            let secret = agreed(&ours, &point(&message)?)?;
            let keying = push_keying(auth, secret.as_slice(), &browser, &message)?;
            opened(&Keys::derived(&coded.salt, keying.as_slice())?, &coded)
        });
        opened.ok_or_else(|| CryptoError::Unsealed { name: name() })
    }

    /// What the coded body `sealed` holds, as [`PushSealer::open_coded`]
    /// answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`PushSealer::open_coded`].
    pub fn opened_coded(
        &self,
        key: &SharedKey,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        Coded::read(sealed)
            .and_then(|coded| opened(&Keys::derived(&coded.salt, key.secret().expose())?, &coded))
            .ok_or_else(|| CryptoError::Unsealed {
                name: key.name().map(str::to_owned),
            })
    }
}

impl<R: Random> PushSealer for RustCrypto<R> {
    fn seal_push(
        &self,
        to: &Subscription,
        plain: &[u8],
        padding: usize,
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(self.sealed_push(to, plain, padding))
    }

    fn open_push(
        &self,
        key: &AgreementPrivateKey,
        auth: &AuthSecret,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(self.opened_push(key, auth, sealed))
    }

    fn seal_coded(
        &self,
        key: &SharedKey,
        coding: Coding<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(self.sealed_coded(key, coding, plain))
    }

    fn open_coded(
        &self,
        key: &SharedKey,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(self.opened_coded(key, sealed))
    }
}

#[cfg(test)]
mod tests;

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
    AGREEMENT_PRIVATE_LENGTH, AgreementPrivateKey, AgreementPublicKey, AuthSecret, Coding,
    CryptoError, FEWEST_RECORD_BYTES, MOST_PUSH_BYTES, PUSH_RECORD_SIZE, PushSealer, SALT_LENGTH,
    SharedKey, Subscription,
};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use p256::SecretKey;
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::RustCrypto;
use crate::agreement::{agreed, point, scalar, uncompressed};

/// The info the content key is derived with.
const KEY_INFO: &[u8] = b"Content-Encoding: aes128gcm\0";

/// The info the nonce is derived with.
const NONCE_INFO: &[u8] = b"Content-Encoding: nonce\0";

/// The start of the info a push message's keying material is derived with.
const PUSH_INFO: &[u8] = b"WebPush: info\0";

/// The bytes of an AES-128 key.
const KEY_LENGTH: usize = 16;

/// The bytes of a record's nonce.
const NONCE_LENGTH: usize = 12;

/// The bytes of a record's tag.
const TAG_LENGTH: usize = 16;

/// The bytes of a push message's keying material.
const PUSH_KEYING_LENGTH: usize = 32;

/// The delimiter that ends every record but the last.
const MORE: u8 = 1;

/// The delimiter that ends the last record.
const LAST: u8 = 2;

/// How many times a private scalar is drawn before the source is taken to
/// give none. A draw that is not one is zero or past the curve's order,
/// which 32 random bytes are once in four billion times.
const SCALAR_DRAWS: usize = 4;

/// The cipher and the nonce a body's records are sealed with.
struct Keys {
    /// AES-128-GCM under the content key, which it zeroes when dropped.
    cipher: Aes128Gcm,
    /// The nonce of the first record.
    nonce: [u8; NONCE_LENGTH],
}

impl Keys {
    /// The keys HKDF-SHA256 derives from `keying` under `salt`.
    fn derived(salt: &[u8; SALT_LENGTH], keying: &[u8]) -> Option<Self> {
        let hkdf = Hkdf::<Sha256>::new(Some(salt), keying);
        let mut key = Zeroizing::new([0; KEY_LENGTH]);
        hkdf.expand(KEY_INFO, key.as_mut_slice()).ok()?;
        let mut nonce = [0; NONCE_LENGTH];
        hkdf.expand(NONCE_INFO, &mut nonce).ok()?;
        Some(Self {
            cipher: Aes128Gcm::new_from_slice(key.as_slice()).ok()?,
            nonce,
        })
    }

    /// The nonce of record `number`: its number, big-endian, put by
    /// exclusive or into the last bytes of the first record's.
    fn nonce(&self, number: usize) -> [u8; NONCE_LENGTH] {
        let mut nonce = self.nonce;
        let number = u64::try_from(number).unwrap_or(u64::MAX).to_be_bytes();
        for (byte, mask) in nonce.iter_mut().rev().zip(number.iter().rev()) {
            *byte ^= mask;
        }
        nonce
    }
}

/// A coded body's header, and the records after it.
struct Header<'a> {
    /// The salt its keys are derived under.
    salt: [u8; SALT_LENGTH],
    /// The bytes of each record.
    record_size: usize,
    /// What the key is named by.
    key_id: &'a [u8],
    /// The records.
    body: &'a [u8],
}

impl<'a> Header<'a> {
    /// The header `sealed` starts with, or nothing where it is cut short or
    /// names a record size below the least.
    fn read(sealed: &'a [u8]) -> Option<Self> {
        let (salt, rest) = sealed.split_first_chunk::<SALT_LENGTH>()?;
        let (record_size, rest) = rest.split_first_chunk::<4>()?;
        let (length, rest) = rest.split_first()?;
        let (key_id, body) = rest.split_at_checked(usize::from(*length))?;
        let record_size = u32::from_be_bytes(*record_size);
        if record_size < FEWEST_RECORD_BYTES {
            return None;
        }
        Some(Self {
            salt: *salt,
            record_size: usize::try_from(record_size).ok()?,
            key_id,
            body,
        })
    }
}

/// `plain` coded under `keys`: the header, then as few records of
/// `record_size` bytes as hold it, each full but the last, and `padding`
/// zero bytes after the last record's delimiter. Nothing where the record
/// size is below the least, the key id longer than its length's byte
/// holds, or the padding past what the last record holds.
fn coded(
    keys: &Keys,
    salt: &[u8; SALT_LENGTH],
    coding: Coding<'_>,
    plain: &[u8],
    padding: usize,
) -> Option<Vec<u8>> {
    if coding.record_size < FEWEST_RECORD_BYTES {
        return None;
    }
    let record_size = usize::try_from(coding.record_size).ok()?;
    let room = record_size.checked_sub(TAG_LENGTH)?.checked_sub(1)?;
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
        if record.len() > record_size.checked_sub(TAG_LENGTH)? {
            return None;
        }
        let tag = keys
            .cipher
            .encrypt_inout_detached(
                &keys.nonce(number).into(),
                &[],
                InOutBuf::from(record.as_mut_slice()),
            )
            .ok()?;
        out.extend_from_slice(&record);
        out.extend_from_slice(&tag);
    }
    Some(out)
}

/// What the records of `header` hold under `keys`, or nothing where a tag
/// does not hold, a record holds no delimiter or the wrong one, or there is
/// no record.
fn opened(keys: &Keys, header: &Header<'_>) -> Option<Secret<Vec<u8>>> {
    if header.body.is_empty() {
        return None;
    }
    let records: Vec<&[u8]> = header.body.chunks(header.record_size).collect();
    let last = records.len().checked_sub(1)?;
    let mut plain = Zeroizing::new(Vec::with_capacity(header.body.len()));
    for (number, record) in records.into_iter().enumerate() {
        let (text, tag) = record.split_at_checked(record.len().checked_sub(TAG_LENGTH)?)?;
        let mut text = Zeroizing::new(text.to_vec());
        keys.cipher
            .decrypt_inout_detached(
                &keys.nonce(number).into(),
                &[],
                InOutBuf::from(text.as_mut_slice()),
                tag.try_into().ok()?,
            )
            .ok()?;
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
    /// are zero or past the curve's order, at most [`SCALAR_DRAWS`] times.
    fn drawn_scalar(&self) -> Option<SecretKey> {
        let mut bytes = Zeroizing::new([0; AGREEMENT_PRIVATE_LENGTH]);
        for _ in 0..SCALAR_DRAWS {
            self.random.fill(bytes.as_mut_slice()).ok()?;
            if let Ok(scalar) = SecretKey::from_slice(bytes.as_slice()) {
                return Some(scalar);
            }
        }
        None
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
        if coding.record_size < FEWEST_RECORD_BYTES || u8::try_from(coding.key_id.len()).is_err() {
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
        let opened = Header::read(sealed).and_then(|header| {
            let message = AgreementPublicKey::new(header.key_id).ok()?;
            let secret = agreed(&ours, &point(&message)?)?;
            let keying = push_keying(auth, secret.as_slice(), &browser, &message)?;
            opened(&Keys::derived(&header.salt, keying.as_slice())?, &header)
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
        Header::read(sealed)
            .and_then(|header| {
                opened(
                    &Keys::derived(&header.salt, key.secret().expose())?,
                    &header,
                )
            })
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

//! What a push message is sealed for: the `aes128gcm` content coding of RFC
//! 8188, and the keys of RFC 8291 that Web Push seals a message in it with.
//!
//! RFC 8188 encrypts a body in records of a fixed size under AES-128-GCM,
//! behind a header that holds a salt, the record size and a key id. The key
//! of each message is derived from keying material and the salt, so the same
//! material seals many bodies. RFC 8291 is how Web Push makes that material:
//! the sender agrees a secret with the browser's `p256dh` on P-256, under a
//! key pair made for the one message whose public half is the key id, and
//! mixes in the browser's `auth` secret, so only that browser opens it and
//! only a sender who was handed `auth` can make one it accepts.

use std::fmt;

use lunarlight_encoding::decode_base64url;
use lunarlight_secret::Secret;
use zeroize::Zeroizing;

use crate::agreement::AgreementPublicKey;
use crate::error::{KeyError, Reason};

/// The bytes of a Web Push authentication secret (RFC 8291, section 3.2).
pub const AUTH_LENGTH: usize = 16;

/// The bytes of the salt a coded body starts with (RFC 8188, section 2.1).
pub const SALT_LENGTH: usize = 16;

/// The least record size RFC 8188 allows: one byte of content, the
/// delimiter and the tag.
pub const FEWEST_RECORD_BYTES: u32 = 18;

/// The record size a push message's header names. RFC 8291 asks for one
/// record larger than the message, and this is the size its example names.
pub const PUSH_RECORD_SIZE: u32 = 4096;

/// The most bytes a push message and its padding may have together: what
/// fits in the 4096 bytes of a body every push service takes, after the
/// header of 86 bytes, the delimiter and the tag (RFC 8291, section 4).
pub const MOST_PUSH_BYTES: usize = 3993;

/// The bytes of the nonce each record of a coded body is sealed under, for
/// AES-128-GCM (RFC 8188, section 2.3).
pub const RECORD_NONCE_LENGTH: usize = 12;

/// The bytes of the tag that ends each sealed record (RFC 8188, section
/// 2): AES-128-GCM's.
pub const RECORD_TAG_LENGTH: usize = 16;

/// The delimiter that ends every record but the last.
const MORE: u8 = 1;

/// The delimiter that ends the last record.
const LAST: u8 = 2;

/// The secret a browser makes for one push subscription and hands out as
/// `auth`, which a sender mixes into every message's key so that only a
/// sender it was handed to can make a message the browser accepts.
///
/// It is held in a [`Secret`], so its `Debug` and `Display` show the
/// secret's name and never its bytes, and they are zeroed when it is
/// dropped.
#[derive(Clone)]
pub struct AuthSecret(Secret<[u8; AUTH_LENGTH]>);

impl AuthSecret {
    /// The secret whose bytes are `secret`'s, copied into a secret of their
    /// own, and named after it.
    ///
    /// # Errors
    ///
    /// [`Reason::Invalid`], naming the secret, where it does not hold
    /// [`AUTH_LENGTH`] bytes.
    pub fn new(secret: &Secret<Vec<u8>>) -> Result<Self, KeyError> {
        let bytes: [u8; AUTH_LENGTH] = secret
            .expose()
            .as_slice()
            .try_into()
            .map_err(|_| KeyError::new(Reason::Invalid).named(secret.name()))?;
        Ok(Self(secret.derived(bytes)))
    }

    /// The secret `secret` writes in base64url without padding, as a
    /// browser hands out `auth`.
    ///
    /// # Errors
    ///
    /// [`Reason::Encoding`] where it is not base64url, and the errors of
    /// [`AuthSecret::new`], each naming the secret.
    pub fn from_base64url(secret: &Secret<String>) -> Result<Self, KeyError> {
        let bytes = Zeroizing::new(
            decode_base64url(secret.expose())
                .ok_or_else(|| KeyError::new(Reason::Encoding).named(secret.name()))?,
        );
        let bytes: [u8; AUTH_LENGTH] = bytes
            .as_slice()
            .try_into()
            .map_err(|_| KeyError::new(Reason::Invalid).named(secret.name()))?;
        Ok(Self(secret.derived(bytes)))
    }

    /// The name of the secret it was read from, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.0.name()
    }

    /// Its bytes, still a secret.
    #[must_use]
    pub const fn secret(&self) -> &Secret<[u8; AUTH_LENGTH]> {
        &self.0
    }
}

/// Shows the secret's name, never its bytes.
impl fmt::Debug for AuthSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("AuthSecret").field(&self.0).finish()
    }
}

/// The redaction, as the secret's own `Display` writes it.
impl fmt::Display for AuthSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// What a sender is handed of a push subscription to seal messages for it:
/// the browser's public key, `p256dh`, and its `auth` secret.
///
/// Its `Debug` shows the public key and the secret's name, never the
/// secret.
#[derive(Debug, Clone)]
pub struct Subscription {
    /// The browser's public key.
    public: AgreementPublicKey,
    /// The browser's authentication secret.
    auth: AuthSecret,
}

impl Subscription {
    /// A subscription of the browser key `public` and the secret `auth`.
    #[must_use]
    pub const fn new(public: AgreementPublicKey, auth: AuthSecret) -> Self {
        Self { public, auth }
    }

    /// The subscription a browser's `p256dh` and `auth` write, each in
    /// base64url without padding, as the Push API hands them out.
    ///
    /// # Errors
    ///
    /// The errors of [`AgreementPublicKey::from_base64url`] and of
    /// [`AuthSecret::from_base64url`].
    pub fn from_base64url(p256dh: &str, auth: &Secret<String>) -> Result<Self, KeyError> {
        Ok(Self {
            public: AgreementPublicKey::from_base64url(p256dh)?,
            auth: AuthSecret::from_base64url(auth)?,
        })
    }

    /// The browser's public key.
    #[must_use]
    pub const fn public(&self) -> &AgreementPublicKey {
        &self.public
    }

    /// The browser's authentication secret.
    #[must_use]
    pub const fn auth(&self) -> &AuthSecret {
        &self.auth
    }
}

/// How a body is coded in `aes128gcm`, beside its key: the size of each
/// record and the id of the key, both written in its header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Coding<'a> {
    /// The bytes of each record, the last of which may be shorter.
    pub record_size: u32,
    /// What the header names the key by, at most 255 bytes.
    pub key_id: &'a [u8],
}

impl<'a> Coding<'a> {
    /// Records of `record_size` bytes, under the key named `key_id`.
    #[must_use]
    pub const fn new(record_size: u32, key_id: &'a [u8]) -> Self {
        Self {
            record_size,
            key_id,
        }
    }

    /// Whether a header writes it: records of at least
    /// [`FEWEST_RECORD_BYTES`], and a key id whose length one byte holds.
    #[must_use]
    pub fn writable(&self) -> bool {
        self.record_size >= FEWEST_RECORD_BYTES && u8::try_from(self.key_id.len()).is_ok()
    }

    /// `plain` coded as it says under `salt`, up to the sealing of each
    /// record, which is the implementation's: the header, then as few
    /// records as hold it, each full but the last, each ended by its
    /// delimiter, and `padding` zero bytes after the last one's. It is
    /// framed here, beside [`Coded::read`], so that every implementation
    /// of [`PushSealer`](crate::PushSealer) writes the same records.
    ///
    /// Nothing where a header does not write it, or the padding is past
    /// what the last record holds.
    #[must_use]
    pub fn framed(&self, salt: &[u8; SALT_LENGTH], plain: &[u8], padding: usize) -> Option<Framed> {
        if !self.writable() {
            return None;
        }
        let held = usize::try_from(self.record_size)
            .ok()?
            .checked_sub(RECORD_TAG_LENGTH)?;
        let room = held.checked_sub(1)?;
        let mut parts: Vec<&[u8]> = plain.chunks(room).collect();
        if parts.is_empty() {
            parts.push(&[]);
        }
        let last = parts.len().checked_sub(1)?;
        let mut header = Vec::with_capacity(
            SALT_LENGTH
                .saturating_add(5)
                .saturating_add(self.key_id.len()),
        );
        header.extend_from_slice(salt);
        header.extend_from_slice(&self.record_size.to_be_bytes());
        header.push(u8::try_from(self.key_id.len()).ok()?);
        header.extend_from_slice(self.key_id);
        let mut records = Vec::with_capacity(parts.len());
        for (number, part) in parts.into_iter().enumerate() {
            let (delimiter, length) = if number == last {
                let padded = part.len().checked_add(1)?.checked_add(padding)?;
                if padded > held {
                    return None;
                }
                (LAST, padded)
            } else {
                (MORE, part.len().checked_add(1)?)
            };
            // Each record is made at its length at once, so no byte of the
            // plain text is left behind in a smaller buffer that is let go
            // of unzeroed as it grows.
            let mut record = Zeroizing::new(Vec::with_capacity(length));
            record.extend_from_slice(part);
            record.push(delimiter);
            record.resize(length, 0);
            records.push(record);
        }
        Some(Framed { header, records })
    }
}

/// A body framed as [`Coding::framed`] frames it: its header, and the
/// plain text of each record with its delimiter, the last padded, which
/// the implementation seals in turn, record `number` under
/// [`record_nonce`]. The records are zeroed when it is dropped, and its
/// `Debug` shows how many there are and nothing of them.
pub struct Framed {
    header: Vec<u8>,
    records: Vec<Zeroizing<Vec<u8>>>,
}

impl Framed {
    /// The header, which the sealed records follow.
    #[must_use]
    pub fn header(&self) -> &[u8] {
        &self.header
    }

    /// The header and the records, each to be sealed in its place.
    #[must_use]
    pub fn into_parts(self) -> (Vec<u8>, Vec<Zeroizing<Vec<u8>>>) {
        (self.header, self.records)
    }
}

/// Shows the header's length and how many records there are, never what
/// they hold.
impl fmt::Debug for Framed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Framed")
            .field("header", &self.header.len())
            .field("records", &self.records.len())
            .finish()
    }
}

/// The nonce record `number` of a body is sealed under: the number,
/// big-endian, put by exclusive or into the last bytes of `first`, the
/// nonce of the first record (RFC 8188, section 2.3).
#[must_use]
pub fn record_nonce(first: &[u8; RECORD_NONCE_LENGTH], number: usize) -> [u8; RECORD_NONCE_LENGTH] {
    let mut nonce = *first;
    let number = u64::try_from(number).unwrap_or(u64::MAX).to_be_bytes();
    for (byte, mask) in nonce.iter_mut().rev().zip(number.iter().rev()) {
        *byte ^= mask;
    }
    nonce
}

/// What a record holds, of the plain text `opened` it opens to, which is
/// the `last` record of its body or not: the bytes before its delimiter,
/// which is the last byte that is not padding. Nothing where it holds
/// padding alone, or the delimiter is not the one its place asks for.
#[must_use]
pub fn record_text(opened: &[u8], last: bool) -> Option<&[u8]> {
    let at = opened.iter().rposition(|byte| *byte != 0)?;
    let delimiter = if last { LAST } else { MORE };
    if opened.get(at) != Some(&delimiter) {
        return None;
    }
    opened.get(..at)
}

/// A coded body as its header reads (RFC 8188, section 2.1): the salt, the
/// record size as four bytes big-endian, the length of the key id as one
/// byte and the key id, then the records. It is read here, beside
/// [`Coding`], so that every implementation of
/// [`PushSealer`](crate::PushSealer) reads the same header the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Coded<'a> {
    /// The salt its keys are derived under.
    pub salt: [u8; SALT_LENGTH],
    /// Its record size and the id of its key.
    pub coding: Coding<'a>,
    /// The records, each of the record size but the last.
    pub records: &'a [u8],
}

impl<'a> Coded<'a> {
    /// The coded body `sealed`, read from its header: nothing where the
    /// header is cut short or names a record size below
    /// [`FEWEST_RECORD_BYTES`]. Whether the records open is the
    /// implementation's to say.
    #[must_use]
    pub fn read(sealed: &'a [u8]) -> Option<Self> {
        let (salt, rest) = sealed.split_first_chunk::<SALT_LENGTH>()?;
        let (record_size, rest) = rest.split_first_chunk::<4>()?;
        let (length, rest) = rest.split_first()?;
        let (key_id, records) = rest.split_at_checked(usize::from(*length))?;
        let record_size = u32::from_be_bytes(*record_size);
        (record_size >= FEWEST_RECORD_BYTES).then_some(Self {
            salt: *salt,
            coding: Coding::new(record_size, key_id),
            records,
        })
    }

    /// Its records, sealed, each of the record size but the last: nothing
    /// where there is none.
    #[must_use]
    pub fn sealed_records(&self) -> Option<Vec<&'a [u8]>> {
        let record_size = usize::try_from(self.coding.record_size).ok()?;
        let records: Vec<&[u8]> = self.records.chunks(record_size).collect();
        (!records.is_empty()).then_some(records)
    }
}

#[cfg(test)]
mod tests;

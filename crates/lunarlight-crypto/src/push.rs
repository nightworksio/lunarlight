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

use lunarlight_secret::Secret;
use zeroize::Zeroizing;

use crate::agreement::AgreementPublicKey;
use crate::base64url::decode_base64url;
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
        Ok(Self(Secret::named_if(secret.name(), bytes)))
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
        Ok(Self(Secret::named_if(secret.name(), bytes)))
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
}

/// A coded body as its header reads (RFC 8188, section 2.1): the salt, the
/// record size as four bytes big-endian, the length of the key id as one
/// byte and the key id, then the records. It is read here, beside
/// [`Coding`], so that every implementation of
/// [`PushSealer`](crate::PushSealer) reads the same header the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
}

#[cfg(test)]
mod tests;

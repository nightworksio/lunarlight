//! A key that signs, owned and read from the text of a secret by the
//! algorithm it signs under.

use std::fmt;

use lunarlight_secret::Secret;

use crate::algorithm::{Algorithm, KeyKind};
use crate::error::KeyError;
use crate::private::{PrivateKey, SharedKey, SigningKey};

/// A key that signs, owned: a secret both sides hold, or a private key.
///
/// A caller that keeps its keys as text among its secrets reads each one
/// once ([`Key::read`]) and signs with it as often as it likes, where a
/// [`SigningKey`] borrows a key for one signature. Its `Debug` and
/// `Display` are its key's, which show the secret's name and never its
/// bytes, and its bytes are zeroed when it is dropped.
#[derive(Debug, Clone)]
pub enum Key {
    /// A secret both sides hold, for an HMAC.
    Shared(SharedKey),
    /// A private key.
    Private(PrivateKey),
}

impl Key {
    /// The key `text` holds for signing under `algorithm`: for an HMAC, the
    /// bytes of the text, as a webhook's signing secret is written
    /// ([`SharedKey::from_text`]); for any other algorithm, the one PEM
    /// block of a private key ([`PrivateKey::from_pem`]). It is named after
    /// the secret.
    ///
    /// The algorithm says which of the two the text is, and no more: a
    /// private key of another kind than the algorithm takes is refused
    /// where it signs, as [`CryptoError::WrongKey`](crate::CryptoError::WrongKey),
    /// which names both. A key written as a JWK, which names its own kind,
    /// is read by [`Jwk::read_secret`](crate::Jwk::read_secret).
    ///
    /// # Errors
    ///
    /// As [`SharedKey::from_text`] or [`PrivateKey::from_pem`] refuses the
    /// text, which a caller that signs in the same step hands on with `?`
    /// as [`CryptoError::Unread`](crate::CryptoError::Unread).
    pub fn read(algorithm: Algorithm, text: &Secret<String>) -> Result<Self, KeyError> {
        match algorithm.key() {
            KeyKind::Shared => SharedKey::from_text(text).map(Self::Shared),
            _ => PrivateKey::from_pem(text).map(Self::Private),
        }
    }

    /// The key, borrowed to sign with.
    #[must_use]
    pub const fn signing(&self) -> SigningKey<'_> {
        match self {
            Self::Shared(key) => SigningKey::Shared(key),
            Self::Private(key) => SigningKey::Private(key),
        }
    }

    /// The kind of the key.
    #[must_use]
    pub const fn kind(&self) -> KeyKind {
        self.signing().kind()
    }

    /// The name of the secret the key was read from, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Shared(key) => key.name(),
            Self::Private(key) => key.name(),
        }
    }
}

impl From<SharedKey> for Key {
    fn from(key: SharedKey) -> Self {
        Self::Shared(key)
    }
}

impl From<PrivateKey> for Key {
    fn from(key: PrivateKey) -> Self {
        Self::Private(key)
    }
}

impl<'a> From<&'a Key> for SigningKey<'a> {
    fn from(key: &'a Key) -> Self {
        key.signing()
    }
}

/// The redaction, as its key's own `Display` writes it.
impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shared(key) => fmt::Display::fmt(key, f),
            Self::Private(key) => fmt::Display::fmt(key, f),
        }
    }
}

#[cfg(test)]
mod tests;

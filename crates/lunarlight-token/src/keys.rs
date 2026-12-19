//! The key new tokens are signed with, and the keys tokens are read under.

use std::fmt;

use lunarlight_crypto::{
    Algorithm, KeyKind, PrivateKey, PublicKey, SharedKey, SigningKey, VerifyingKey,
};

use crate::error::{Error, Kind};
use crate::format::{ED25519_BYTES, HMAC_BYTES, name};

/// The fewest bytes of a shared key a token is signed with: 256 bits, as
/// many as the HMAC's hash. A shorter key can be guessed, and a key that
/// is guessed signs anything.
pub const FEWEST_KEY_BYTES: usize = 32;

/// The one key new tokens are signed with, under its id.
///
/// A key is rotated by signing with a new one under a new id while
/// [`Keys`] still holds the old one, and dropping the old once the last
/// token it signed has expired.
#[derive(Clone)]
pub struct Signing {
    id: String,
    key: Signs,
}

/// A key that signs, by the algorithm it signs with.
#[derive(Clone)]
enum Signs {
    Hmac(SharedKey),
    Ed25519(PrivateKey),
}

impl Signing {
    /// Tokens signed with HMAC-SHA-256 under `key`, named `id`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKeyId`] where `id` is not a name a token carries, and
    /// [`Kind::WeakKey`] where `key` is shorter than [`FEWEST_KEY_BYTES`].
    pub fn hmac(id: &str, key: SharedKey) -> Result<Self, Error> {
        Ok(Self {
            id: key_id(id)?,
            key: Signs::Hmac(strong(key)?),
        })
    }

    /// Tokens signed with Ed25519 by `key`, named `id`. Whoever reads them
    /// holds its public half under the same id.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKeyId`] where `id` is not a name a token carries, and
    /// [`Kind::WrongKey`] where `key` is not an Ed25519 key.
    pub fn ed25519(id: &str, key: PrivateKey) -> Result<Self, Error> {
        let id = key_id(id)?;
        if key.kind() != KeyKind::Ed25519 {
            return Err(Error::new(Kind::WrongKey));
        }
        Ok(Self {
            id,
            key: Signs::Ed25519(key),
        })
    }

    /// The id its tokens carry.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The algorithm it signs with, and the key as the [`Signer`](lunarlight_crypto::Signer)
    /// port takes it.
    pub(crate) const fn signer(&self) -> (Algorithm, SigningKey<'_>) {
        match &self.key {
            Signs::Hmac(key) => (Algorithm::HmacSha256, SigningKey::Shared(key)),
            Signs::Ed25519(key) => (Algorithm::Ed25519, SigningKey::Private(key)),
        }
    }
}

/// Its id and its algorithm, never the key.
impl fmt::Debug for Signing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Signing")
            .field("id", &self.id)
            .field("algorithm", &self.signer().0)
            .finish_non_exhaustive()
    }
}

/// Every key a token is read under, each by its id.
///
/// A token names the id of the key it was signed under, and is read under
/// that key alone, by the algorithm the key is for: a token cannot ask for
/// another. So keys of both kinds are held side by side, and an old key
/// keeps reading what it signed while a new one signs.
#[derive(Clone, Default)]
pub struct Keys(Vec<(String, Reads)>);

/// A key that reads, by the algorithm it checks.
#[derive(Clone)]
enum Reads {
    Hmac(SharedKey),
    Ed25519(PublicKey),
}

impl Keys {
    /// No keys, which read no token.
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// These keys, and tokens signed with HMAC-SHA-256 under `key`, named
    /// `id`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKeyId`] where `id` is not a name a token carries or names
    /// a key already held, and [`Kind::WeakKey`] where `key` is shorter
    /// than [`FEWEST_KEY_BYTES`].
    pub fn hmac(self, id: &str, key: SharedKey) -> Result<Self, Error> {
        let id = self.fresh(id)?;
        let key = strong(key)?;
        Ok(self.with(id, Reads::Hmac(key)))
    }

    /// These keys, and tokens signed with Ed25519 by the private half of
    /// `key`, named `id`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKeyId`] where `id` is not a name a token carries or names
    /// a key already held, and [`Kind::WrongKey`] where `key` is not an
    /// Ed25519 key.
    pub fn ed25519(self, id: &str, key: PublicKey) -> Result<Self, Error> {
        let id = self.fresh(id)?;
        if key.kind() != KeyKind::Ed25519 {
            return Err(Error::new(Kind::WrongKey));
        }
        Ok(self.with(id, Reads::Ed25519(key)))
    }

    /// The ids of the keys, in the order they were added.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(id, _)| id.as_str())
    }

    /// How many keys there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are none, so no token is read.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The algorithm the key `id` checks, the key as the
    /// [`Verifier`](lunarlight_crypto::Verifier) port takes it, and how
    /// long a signature by it is.
    pub(crate) fn reader(&self, id: &str) -> Option<(Algorithm, VerifyingKey<'_>, usize)> {
        self.0
            .iter()
            .find(|(held, _)| held == id)
            .map(|(_, key)| match key {
                Reads::Hmac(key) => (Algorithm::HmacSha256, VerifyingKey::Shared(key), HMAC_BYTES),
                Reads::Ed25519(key) => {
                    (Algorithm::Ed25519, VerifyingKey::Public(key), ED25519_BYTES)
                }
            })
    }

    /// `id`, where it is a name and no key has it yet.
    fn fresh(&self, id: &str) -> Result<String, Error> {
        let id = key_id(id)?;
        if self.reader(&id).is_some() {
            return Err(Error::new(Kind::BadKeyId));
        }
        Ok(id)
    }

    /// These keys and `key`, under `id`.
    fn with(mut self, id: String, key: Reads) -> Self {
        self.0.push((id, key));
        self
    }
}

/// The id of each key and the algorithm it checks, never a key.
impl fmt::Debug for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.0.iter().map(|(id, key)| {
                let algorithm = match key {
                    Reads::Hmac(_) => Algorithm::HmacSha256,
                    Reads::Ed25519(_) => Algorithm::Ed25519,
                };
                (id, algorithm)
            }))
            .finish()
    }
}

/// `id`, where it is a name a token carries.
fn key_id(id: &str) -> Result<String, Error> {
    if name(id) {
        Ok(id.to_owned())
    } else {
        Err(Error::new(Kind::BadKeyId))
    }
}

/// `key`, where it is at least [`FEWEST_KEY_BYTES`] long: a token's key
/// and a code's alike.
pub(crate) fn strong(key: SharedKey) -> Result<SharedKey, Error> {
    if key.secret().expose().len() < FEWEST_KEY_BYTES {
        return Err(Error::new(Kind::WeakKey));
    }
    Ok(key)
}

#[cfg(test)]
mod tests;

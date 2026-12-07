//! The keys of a sealed box, as libsodium's `crypto_box_seal` defines it:
//! an X25519 key pair, each half its 32 bytes and nothing around them.
//!
//! A sealed box is how a value is handed to whoever holds a private key,
//! by a sender who keeps nothing that opens it again: a service that takes
//! a secret's value from its users publishes the public half, and a client
//! seals the value under it. These keys are not read from PEM or a JWK,
//! because they are not handed out in either: libsodium writes them as
//! their bytes, and a service hands them out as those bytes in base64.

use std::fmt;

use lunarlight_secret::Secret;

use crate::error::{KeyError, Reason};

/// The bytes of either half of a sealed box's key pair.
pub const BOX_KEY_LENGTH: usize = 32;

/// The bytes a sealed box adds to what it holds: the ephemeral public key
/// it was sealed with, and the tag. libsodium names it
/// `crypto_box_SEALBYTES`.
pub const BOX_SEAL_BYTES: usize = 48;

/// The public half of a sealed box's key pair: what a value is sealed
/// under. It is no secret, and shows its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BoxPublicKey([u8; BOX_KEY_LENGTH]);

impl BoxPublicKey {
    /// The key whose bytes are `bytes`.
    ///
    /// # Errors
    ///
    /// [`Reason::Invalid`] where there are not [`BOX_KEY_LENGTH`] of them.
    /// A key of the right length whose point has a small order is read, and
    /// refused by whatever seals under it, as libsodium refuses it.
    pub fn new(bytes: &[u8]) -> Result<Self, KeyError> {
        bytes
            .try_into()
            .map(Self)
            .map_err(|_| KeyError::new(Reason::Invalid))
    }

    /// The key's bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; BOX_KEY_LENGTH] {
        &self.0
    }
}

impl From<[u8; BOX_KEY_LENGTH]> for BoxPublicKey {
    fn from(bytes: [u8; BOX_KEY_LENGTH]) -> Self {
        Self(bytes)
    }
}

/// The private half of a sealed box's key pair: what opens a value sealed
/// under its public half.
///
/// Any 32 bytes are a key: X25519 clears and sets the bits it needs as it
/// uses one. It is held in a [`Secret`], so its `Debug` and `Display` show
/// the secret's name and never its bytes, and they are zeroed when it is
/// dropped.
#[derive(Clone)]
pub struct BoxPrivateKey(Secret<[u8; BOX_KEY_LENGTH]>);

impl BoxPrivateKey {
    /// The key whose bytes are `secret`'s, copied into a secret of their
    /// own: `secret` is still the caller's to drop, which zeroes it. It is
    /// named after the secret.
    ///
    /// # Errors
    ///
    /// [`Reason::Invalid`], naming the secret, where it does not hold
    /// [`BOX_KEY_LENGTH`] bytes.
    pub fn new(secret: &Secret<Vec<u8>>) -> Result<Self, KeyError> {
        let bytes: [u8; BOX_KEY_LENGTH] = secret
            .expose()
            .as_slice()
            .try_into()
            .map_err(|_| KeyError::new(Reason::Invalid).named(secret.name()))?;
        Ok(Self(match secret.name() {
            Some(name) => Secret::named(name, bytes),
            None => Secret::new(bytes),
        }))
    }

    /// The name of the secret the key was read from, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.0.name()
    }

    /// The key's bytes, still a secret.
    #[must_use]
    pub const fn secret(&self) -> &Secret<[u8; BOX_KEY_LENGTH]> {
        &self.0
    }
}

/// Shows the secret's name, never its bytes.
impl fmt::Debug for BoxPrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("BoxPrivateKey").field(&self.0).finish()
    }
}

/// The redaction, as the secret's own `Display` writes it.
impl fmt::Display for BoxPrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests;

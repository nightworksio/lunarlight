//! The keys of an elliptic curve Diffie-Hellman agreement on P-256: a
//! public point and a private scalar, each as the bytes it is handed out
//! as.
//!
//! Two parties that each hold a key pair agree on one secret from their own
//! private half and the other's public half, and nobody who sees only the
//! public halves can. Web Push is the agreement's best-known use: a browser
//! hands out the public half of a pair it made for one subscription as
//! `p256dh`, the uncompressed point in base64url, and a sender agrees a
//! secret with it for every message.
//!
//! The keys are read by their length and form here. Whether a point is on
//! the curve and a scalar below its order is arithmetic of the curve, which
//! the implementation of [`KeyAgreement`](crate::KeyAgreement) does, and
//! refuses as [`CryptoError::Refused`](crate::CryptoError::Refused).

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lunarlight_secret::Secret;
use zeroize::Zeroizing;

use crate::error::{KeyError, Reason};

/// The bytes of a public point on P-256 with both of its coordinates:
/// `0x04`, then `x` and `y`, 32 bytes each.
pub const AGREEMENT_PUBLIC_LENGTH: usize = 65;

/// The bytes of a private scalar on P-256, big-endian.
pub const AGREEMENT_PRIVATE_LENGTH: usize = 32;

/// The bytes of the secret two keys agree on: the `x` coordinate of the
/// point they make together.
pub const AGREED_LENGTH: usize = 32;

/// The first byte of a point written with both of its coordinates.
const UNCOMPRESSED: u8 = 0x04;

/// The public half of a key pair an agreement is made with: a point on
/// P-256, uncompressed. It is no secret, and shows its bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct AgreementPublicKey([u8; AGREEMENT_PUBLIC_LENGTH]);

impl AgreementPublicKey {
    /// The key whose point `bytes` writes.
    ///
    /// # Errors
    ///
    /// [`Reason::Invalid`] where there are not [`AGREEMENT_PUBLIC_LENGTH`]
    /// of them, and [`Reason::Unsupported`] where they do not start with
    /// `0x04`: a compressed point, which Web Push never hands out.
    pub fn new(bytes: &[u8]) -> Result<Self, KeyError> {
        let point: [u8; AGREEMENT_PUBLIC_LENGTH] = bytes
            .try_into()
            .map_err(|_| KeyError::new(Reason::Invalid))?;
        if point.first() != Some(&UNCOMPRESSED) {
            return Err(KeyError::new(Reason::Unsupported));
        }
        Ok(Self(point))
    }

    /// The key whose point `text` writes in base64url without padding, as a
    /// browser hands out `p256dh`.
    ///
    /// # Errors
    ///
    /// [`Reason::Encoding`] where it is not base64url, and the errors of
    /// [`AgreementPublicKey::new`].
    pub fn from_base64url(text: &str) -> Result<Self, KeyError> {
        let bytes = URL_SAFE_NO_PAD
            .decode(text.trim())
            .map_err(|_| KeyError::new(Reason::Encoding))?;
        Self::new(&bytes)
    }

    /// The point's bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; AGREEMENT_PUBLIC_LENGTH] {
        &self.0
    }

    /// The point in base64url without padding, as `p256dh` is written.
    #[must_use]
    pub fn to_base64url(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }
}

/// Shows the point in base64url, as it is handed out.
impl fmt::Debug for AgreementPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("AgreementPublicKey")
            .field(&self.to_base64url())
            .finish()
    }
}

/// The private half of a key pair an agreement is made with: a scalar on
/// P-256.
///
/// It is held in a [`Secret`], so its `Debug` and `Display` show the
/// secret's name and never its bytes, and they are zeroed when it is
/// dropped.
#[derive(Clone)]
pub struct AgreementPrivateKey(Secret<[u8; AGREEMENT_PRIVATE_LENGTH]>);

impl AgreementPrivateKey {
    /// The key whose scalar is `secret`'s bytes, copied into a secret of
    /// their own: `secret` is still the caller's to drop, which zeroes it.
    /// It is named after the secret.
    ///
    /// # Errors
    ///
    /// [`Reason::Invalid`], naming the secret, where it does not hold
    /// [`AGREEMENT_PRIVATE_LENGTH`] bytes.
    pub fn new(secret: &Secret<Vec<u8>>) -> Result<Self, KeyError> {
        let bytes: [u8; AGREEMENT_PRIVATE_LENGTH] = secret
            .expose()
            .as_slice()
            .try_into()
            .map_err(|_| KeyError::new(Reason::Invalid).named(secret.name()))?;
        Ok(Self(named(secret.name(), bytes)))
    }

    /// The key whose scalar `secret` writes in base64url without padding.
    ///
    /// # Errors
    ///
    /// [`Reason::Encoding`] where it is not base64url, and the errors of
    /// [`AgreementPrivateKey::new`], each naming the secret.
    pub fn from_base64url(secret: &Secret<String>) -> Result<Self, KeyError> {
        let bytes = Zeroizing::new(
            URL_SAFE_NO_PAD
                .decode(secret.expose().trim())
                .map_err(|_| KeyError::new(Reason::Encoding).named(secret.name()))?,
        );
        let bytes: [u8; AGREEMENT_PRIVATE_LENGTH] = bytes
            .as_slice()
            .try_into()
            .map_err(|_| KeyError::new(Reason::Invalid).named(secret.name()))?;
        Ok(Self(named(secret.name(), bytes)))
    }

    /// The name of the secret the key was read from, where it has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.0.name()
    }

    /// The scalar's bytes, still a secret.
    #[must_use]
    pub const fn secret(&self) -> &Secret<[u8; AGREEMENT_PRIVATE_LENGTH]> {
        &self.0
    }
}

/// Shows the secret's name, never its bytes.
impl fmt::Debug for AgreementPrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("AgreementPrivateKey").field(&self.0).finish()
    }
}

/// The redaction, as the secret's own `Display` writes it.
impl fmt::Display for AgreementPrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// `bytes` as a secret named `name`, where there is one.
pub(crate) fn named<const N: usize>(name: Option<&str>, bytes: [u8; N]) -> Secret<[u8; N]> {
    match name {
        Some(name) => Secret::named(name, bytes),
        None => Secret::new(bytes),
    }
}

#[cfg(test)]
mod tests;

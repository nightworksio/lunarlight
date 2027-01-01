//! Elliptic curve Diffie-Hellman on P-256 in pure Rust, with the arithmetic
//! the ECDSA of the same curve is made with.
//!
//! The agreed secret is the `x` coordinate of the point a private scalar
//! makes of a public point (SEC 1, section 3.3.1). A public point is read
//! by the library, which takes only a point on the curve and never the
//! point at infinity: one off the curve can give away the private scalar it
//! is multiplied by. A private scalar is taken only where it is not zero
//! and is below the curve's order. The curve's cofactor is one, so a point
//! on it is in the group, and the product of two such is never the point at
//! infinity.

use std::future::{Future, ready};
use std::ops::Mul as _;

use lunarlight_crypto::{
    AGREED_LENGTH, AGREEMENT_PUBLIC_LENGTH, AgreementPrivateKey, AgreementPublicKey, CryptoError,
    KeyAgreement,
};
use lunarlight_secret::Secret;
use p256::elliptic_curve::point::AffineCoordinates as _;
use p256::{PublicKey, SecretKey};
use zeroize::Zeroizing;

use crate::RustCrypto;

/// The scalar `key` holds, or nothing where it is zero or not below the
/// curve's order.
pub(crate) fn scalar(key: &AgreementPrivateKey) -> Option<SecretKey> {
    SecretKey::from_slice(key.secret().expose()).ok()
}

/// The point `key` writes, or nothing where it is not on the curve.
pub(crate) fn point(key: &AgreementPublicKey) -> Option<PublicKey> {
    PublicKey::from_sec1_bytes(key.as_bytes()).ok()
}

/// The secret `scalar` agrees with `point`.
pub(crate) fn agreed(
    scalar: &SecretKey,
    point: &PublicKey,
) -> Option<Zeroizing<[u8; AGREED_LENGTH]>> {
    // A point times a scalar is a point of the curve, whatever they are.
    let shared = point.to_projective().mul(*scalar.to_nonzero_scalar());
    let shared = shared.to_affine();
    let x = Zeroizing::new(shared.x());
    let bytes: [u8; AGREED_LENGTH] = x.as_slice().try_into().ok()?;
    Some(Zeroizing::new(bytes))
}

/// The public half of `scalar`, uncompressed: `0x04`, then `x` and `y`.
pub(crate) fn uncompressed(scalar: &SecretKey) -> Option<AgreementPublicKey> {
    let public = scalar.public_key();
    let point = public.as_affine();
    let mut bytes = Vec::with_capacity(AGREEMENT_PUBLIC_LENGTH);
    bytes.push(0x04);
    bytes.extend_from_slice(&point.x());
    bytes.extend_from_slice(&point.y());
    AgreementPublicKey::new(&bytes).ok()
}

/// Agreeing and the public half of a key draw nothing, so an implementation
/// made with no source of random bytes does both.
impl<R> RustCrypto<R> {
    /// The secret `key` agrees with `with`, as [`KeyAgreement::agree`]
    /// answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`KeyAgreement::agree`]: [`CryptoError::Refused`] where `with` is
    /// not on the curve or `key` is not a scalar of it.
    pub fn agreed(
        &self,
        key: &AgreementPrivateKey,
        with: &AgreementPublicKey,
    ) -> Result<Secret<[u8; AGREED_LENGTH]>, CryptoError> {
        let refused = || CryptoError::Refused {
            name: key.name().map(str::to_owned),
        };
        let scalar = scalar(key).ok_or_else(refused)?;
        let point = point(with).ok_or_else(refused)?;
        let secret = agreed(&scalar, &point).ok_or_else(refused)?;
        Ok(Secret::new(*secret))
    }

    /// The public half of `key`, as [`KeyAgreement::agreement_public`]
    /// answers it, at once.
    ///
    /// # Errors
    ///
    /// As [`KeyAgreement::agreement_public`].
    pub fn agreement_public_half(
        &self,
        key: &AgreementPrivateKey,
    ) -> Result<AgreementPublicKey, CryptoError> {
        scalar(key)
            .as_ref()
            .and_then(uncompressed)
            .ok_or_else(|| CryptoError::Refused {
                name: key.name().map(str::to_owned),
            })
    }
}

impl<R: Sync> KeyAgreement for RustCrypto<R> {
    fn agree(
        &self,
        key: &AgreementPrivateKey,
        with: &AgreementPublicKey,
    ) -> impl Future<Output = Result<Secret<[u8; AGREED_LENGTH]>, CryptoError>> + Send {
        ready(self.agreed(key, with))
    }

    fn agreement_public(
        &self,
        key: &AgreementPrivateKey,
    ) -> impl Future<Output = Result<AgreementPublicKey, CryptoError>> + Send {
        ready(self.agreement_public_half(key))
    }
}

#[cfg(test)]
mod tests;

//! Ed25519, checked strictly.
//!
//! RFC 8032 leaves a verifier room: it may take a key or a signature's point
//! of small order, a point written with a coordinate that is not reduced,
//! and a scalar that is not. Each of those lets one signature fit more than
//! one message, or one message have more than one signature, which a
//! verifier that remembers what it has seen must not allow. So all of them
//! are refused here, as libsodium refuses them, and every implementation of
//! the port answers the same.

use ed25519_dalek::{Signature, VerifyingKey};
use lunarlight_crypto::{ED25519_LENGTH, ed25519_weak};

/// The bytes of an Ed25519 signature: a point and a scalar.
const SIGNATURE_LENGTH: usize = 64;

/// Whether `signature` is the signature of `message` by `key`.
///
/// A key or a signature's point that [`ed25519_weak`] names, of small
/// order or not written canonically, is refused first, as every
/// implementation of the port refuses it. The library's strict check then
/// refuses a scalar that is not reduced, and would refuse the weak points
/// of a signature itself; a key that is not written canonically it would
/// take.
pub(crate) fn holds(key: &[u8; ED25519_LENGTH], message: &[u8], signature: &[u8]) -> bool {
    let Ok(signature) = <&[u8; SIGNATURE_LENGTH]>::try_from(signature) else {
        return false;
    };
    // The library refuses a weak point of the signature itself, and a weak
    // key too, but one written with a coordinate that is not reduced, which
    // no one can sign for without its discrete logarithm. The answer is the
    // same whichever of the two is weak, so both are refused in one check.
    let points = [Some(key.as_slice()), signature.get(..ED25519_LENGTH)];
    if points
        .into_iter()
        .any(|point| point.is_none_or(ed25519_weak))
    {
        return false;
    }
    VerifyingKey::from_bytes(key).is_ok_and(|key| {
        key.verify_strict(message, &Signature::from_bytes(signature))
            .is_ok()
    })
}

#[cfg(test)]
mod tests;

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
use lunarlight_crypto::ED25519_LENGTH;

/// The bytes of an Ed25519 signature: a point and a scalar.
const SIGNATURE_LENGTH: usize = 64;

/// The first byte of the field's prime, 2^255 - 19, written as a coordinate
/// is: least byte first. Every byte after it is `0xff`, and the last `0x7f`.
const PRIME_FIRST: u8 = 0xed;

/// Whether `signature` is the signature of `message` by `key`.
///
/// The library's strict check refuses a point of small order in the key or
/// the signature, a scalar that is not reduced, and a signature's point that
/// is not written canonically, since it compares the point's bytes. A key
/// that is not written canonically it would take, so that is refused first.
pub(crate) fn holds(key: &[u8; ED25519_LENGTH], message: &[u8], signature: &[u8]) -> bool {
    let Ok(signature) = <&[u8; SIGNATURE_LENGTH]>::try_from(signature) else {
        return false;
    };
    if !canonical(key) {
        return false;
    }
    VerifyingKey::from_bytes(key).is_ok_and(|key| {
        key.verify_strict(message, &Signature::from_bytes(signature))
            .is_ok()
    })
}

/// Whether the coordinate a point is written with is reduced: less than the
/// field's prime, once the bit that carries the other coordinate's sign is
/// taken off. One that is not is a second spelling of another point.
pub(crate) fn canonical(point: &[u8; ED25519_LENGTH]) -> bool {
    let [first, middle @ .., last] = point;
    // Every byte but the first is as large as it can be, as the prime's are.
    let full = *last & 0x7f == 0x7f && middle.iter().all(|byte| *byte == 0xff);
    !(full && *first >= PRIME_FIRST)
}

#[cfg(test)]
mod tests;

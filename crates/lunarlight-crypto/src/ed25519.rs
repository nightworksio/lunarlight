//! The Ed25519 points a strict verifier refuses.
//!
//! RFC 8032 leaves a verifier room: it may take a key or a signature's point
//! of small order, and a point written with a coordinate that is not
//! reduced. Each of those lets one signature fit more than one message, or
//! one message have more than one signature, which a verifier that
//! remembers what it has seen must not allow. No library refuses all of
//! them by itself in every version, so every implementation of the ports
//! refuses them here before its library is asked, and each answers the
//! same.

use crate::ED25519_LENGTH;

/// The `y` of each point of order eight, its sign taken off. With the
/// points of order one, two and four, which [`ed25519_weak`] reads from
/// the bytes, they are every point of small order.
const ORDER_EIGHT: [[u8; ED25519_LENGTH]; 2] = [
    [
        0x26, 0xe8, 0x95, 0x8f, 0xc2, 0xb2, 0x27, 0xb0, 0x45, 0xc3, 0xf4, 0x89, 0xf2, 0xef, 0x98,
        0xf0, 0xd5, 0xdf, 0xac, 0x05, 0xd3, 0xc6, 0x33, 0x39, 0xb1, 0x38, 0x02, 0x88, 0x6d, 0x53,
        0xfc, 0x05,
    ],
    [
        0xc7, 0x17, 0x6a, 0x70, 0x3d, 0x4d, 0xd8, 0x4f, 0xba, 0x3c, 0x0b, 0x76, 0x0d, 0x10, 0x67,
        0x0f, 0x2a, 0x20, 0x53, 0xfa, 0x2c, 0x39, 0xcc, 0xc6, 0x4e, 0xc7, 0xfd, 0x77, 0x92, 0xac,
        0x03, 0x7a,
    ],
];

/// The first byte of the field's prime less one, 2^255 − 20, written as a
/// coordinate is: least byte first. Every byte after it is `0xff`, and the
/// last `0x7f`.
const PRIME_LESS_ONE_FIRST: u8 = 0xec;

/// Whether the 32 bytes `point`, an Ed25519 point as it is written, its `y`
/// least byte first and the sign of its `x` in the top bit, are a point a
/// strict verifier refuses, in a key or as the first half of a signature:
/// one of small order, or one whose coordinate is not reduced. Either sign
/// of a point is refused alike, so its sign is taken off first; bytes of
/// another length are no point, and the library refuses them itself.
#[must_use]
pub fn ed25519_weak(point: &[u8]) -> bool {
    let Ok(mut unsigned) = <[u8; ED25519_LENGTH]>::try_from(point) else {
        return false;
    };
    if let Some(top) = unsigned.last_mut() {
        *top &= 0x7f;
    }
    let [first, middle @ .., last] = unsigned;
    // `y` is 0 or 1: the two points of order four, and the neutral point.
    let low = first <= 1 && middle.iter().all(|byte| *byte == 0) && last == 0;
    // `y` is the prime less one, the point of order two, or not below the
    // prime, which is a second spelling of a point that is below it.
    let high = first >= PRIME_LESS_ONE_FIRST
        && middle.iter().all(|byte| *byte == 0xff)
        && last == 0x7f;
    low || high || ORDER_EIGHT.contains(&unsigned)
}

#[cfg(test)]
mod tests;

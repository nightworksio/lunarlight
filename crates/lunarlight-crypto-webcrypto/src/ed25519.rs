//! What RFC 8032 has a verifier of an Ed25519 signature check that a host
//! may leave unchecked, checked here so the answer is the same on every
//! host.

/// The order of the group Ed25519 signs in, `L`, little-endian, as a
/// signature writes its scalar (RFC 8032, section 5.1).
const ORDER: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
];

/// Whether `scalar`, an Ed25519 signature's `S`, is below the group's order,
/// as RFC 8032 has a verifier check (section 5.1.7): an `S` that is not is
/// a second signature of the same message, which a host may or may not
/// refuse. Both are little-endian, so they compare from their last byte.
pub(crate) fn reduced(scalar: &[u8]) -> bool {
    scalar.len() == ORDER.len() && scalar.iter().rev().lt(ORDER.iter().rev())
}

#[cfg(test)]
mod tests;

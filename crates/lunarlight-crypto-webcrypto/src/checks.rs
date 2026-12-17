//! What is asked of a key, a signature or a host's answer before or after
//! WebCrypto is, in Rust alone, so the answer is the same on every host and
//! the tests run it on any target.

use lunarlight_crypto::{
    AGREEMENT_PRIVATE_LENGTH, ED25519_LENGTH, Material, PublicKey, SALT_LENGTH, ed25519_weak,
};
use lunarlight_crypto_rustcrypto::MOST_SCALAR_DRAWS;
use lunarlight_rand::Random;
use zeroize::Zeroizing;

use crate::ed25519::reduced;

/// The order of P-256, big-endian: a private scalar is below it.
const ORDER: [u8; AGREEMENT_PRIVATE_LENGTH] = [
    0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63, 0x25, 0x51,
];

/// The bytes of an Ed25519 signature: a point and a scalar.
const ED25519_SIGNATURE: usize = 64;

/// Whether `scalar`, read big-endian, is a scalar of the curve: not zero,
/// and below its order. Two arrays of one length compare as the numbers
/// they write.
pub(crate) fn is_scalar(scalar: &[u8; AGREEMENT_PRIVATE_LENGTH]) -> bool {
    scalar.iter().any(|byte| *byte != 0) && *scalar < ORDER
}

/// A private scalar drawn from `random`: 32 bytes read big-endian, drawn
/// again where they are zero or not below the curve's order, at most
/// [`MOST_SCALAR_DRAWS`] times, as every implementation draws one, so the
/// same bytes make the same message.
pub(crate) fn drawn_scalar<R: Random>(
    random: &R,
) -> Option<Zeroizing<[u8; AGREEMENT_PRIVATE_LENGTH]>> {
    let mut bytes = Zeroizing::new([0; AGREEMENT_PRIVATE_LENGTH]);
    for _ in 0..MOST_SCALAR_DRAWS {
        random.fill(bytes.as_mut_slice()).ok()?;
        if is_scalar(&bytes) {
            return Some(bytes);
        }
    }
    None
}

/// A salt drawn from `random`.
pub(crate) fn drawn_salt<R: Random>(random: &R) -> Option<[u8; SALT_LENGTH]> {
    // The source fills every byte before one is read. The buffer is made
    // with `default` rather than written out as zeros, which a scanner of
    // hard-coded salts would take for the salt itself.
    let mut salt = <[u8; SALT_LENGTH]>::default();
    random.fill(&mut salt).ok()?;
    Some(salt)
}

/// Whether `signature` is of the form `key` writes one in, which a
/// signature of `key`'s is, before WebCrypto checks it: an Ed25519 one 64
/// bytes, of a key and a point that [`ed25519_weak`] does not name and a
/// scalar below the group's order, as no implementation of the port takes
/// the others; an ECDSA one twice its curve's length; and an RSA one as
/// long as the modulus in bytes, as RFC 8017 has a verifier check first.
/// A key of another kind writes none WebCrypto checks.
pub(crate) fn fits(key: &PublicKey, signature: &[u8]) -> bool {
    match key.material() {
        Material::Ed25519(point) => {
            signature
                .split_at_checked(ED25519_LENGTH)
                .is_some_and(|(point_of, scalar_of)| {
                    signature.len() == ED25519_SIGNATURE
                        && !ed25519_weak(point)
                        && !ed25519_weak(point_of)
                        && reduced(scalar_of)
                })
        }
        Material::Rsa { .. } => signature.len() == key.bits().div_ceil(8),
        Material::Ec { curve, .. } => curve.length().checked_mul(2) == Some(signature.len()),
        _ => false,
    }
}

/// Whether a host threw `name`, the name of what it threw, because it does
/// not carry what it was asked for, which WebCrypto names
/// `NotSupportedError`: a host without Ed25519, say, rather than a key it
/// refuses.
pub(crate) fn unsupported(name: Option<&str>) -> bool {
    name == Some("NotSupportedError")
}

#[cfg(test)]
mod tests;

//! The keys of a PKCS#12 bundle derived from its password: RFC 7292's own
//! derivation, which its MAC and its first ciphers are keyed by, and RFC
//! 8018's PBKDF2.

use lunarlight_crypto::Hash;
use sha1::Sha1;
use sha2::{Sha256, Sha384, Sha512};
use zeroize::Zeroizing;

/// What RFC 7292's derivation makes bytes for, its appendix B.3's `ID`, so
/// that one password and salt give each use bytes of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Use {
    /// A key a value is encrypted under.
    Key = 1,
    /// The IV it is encrypted from.
    Iv = 2,
    /// A key a MAC is taken with.
    Mac = 3,
}

/// The `length` bytes RFC 7292's appendix B.2 derives for `purpose` from
/// `password` and `salt` with `iterations` of `hash`: the hash of a block of
/// the identifier, the salt and the password, each repeated to a whole
/// number of blocks, hashed again `iterations` less one times; and for more
/// bytes than one hash has, the same again with each block of the salt and
/// the password raised by the last hash.
///
/// The password is a `BMPString` ending in two zero bytes: UTF-16, as
/// OpenSSL writes a password of characters past the first plane, in two
/// units each.
pub(super) fn derived(
    hash: Hash,
    purpose: Use,
    password: &str,
    salt: &[u8],
    iterations: u32,
    length: usize,
) -> Zeroizing<Vec<u8>> {
    let block = block_length(hash);
    let units = password.encode_utf16().chain([0]);
    let unicode: Zeroizing<Vec<u8>> = Zeroizing::new(units.flat_map(u16::to_be_bytes).collect());
    // Each run of bytes is joined whole, so no part grown out of is left
    // with the password in it.
    let (salted, repeated) = (filled(salt, block), filled(&unicode, block));
    let mut held = Zeroizing::new([salted.as_slice(), repeated.as_slice()].concat());
    let identifier = vec![purpose as u8; block];
    let mut out = Zeroizing::new(Vec::with_capacity(length));
    for _ in 0..length.div_ceil(hash.length()) {
        let input = Zeroizing::new([identifier.as_slice(), held.as_slice()].concat());
        let mut link = Zeroizing::new(hash.digest(&input));
        for _ in 1..iterations {
            link = Zeroizing::new(hash.digest(&link));
        }
        let left = length.saturating_sub(out.len());
        out.extend(link.iter().take(left));
        for raised in held.chunks_exact_mut(block) {
            raise(raised, &link);
        }
    }
    out
}

/// How many bytes `hash` hashes at a time, which RFC 7292's derivation
/// fills its salt and its password out to.
const fn block_length(hash: Hash) -> usize {
    match hash {
        Hash::Sha1 | Hash::Sha256 => 64,
        Hash::Sha384 | Hash::Sha512 => 128,
    }
}

/// `bytes` repeated to the least whole number of blocks of `block` bytes
/// that holds them.
pub(super) fn filled(bytes: &[u8], block: usize) -> Zeroizing<Vec<u8>> {
    let length = bytes.len().next_multiple_of(block);
    Zeroizing::new(bytes.iter().copied().cycle().take(length).collect())
}

/// Adds `link`, repeated to as many bytes, and one to the big-endian number
/// `block`, whose carry past its first byte is let go.
fn raise(block: &mut [u8], link: &[u8]) {
    let added = filled(link, block.len());
    let mut carry = 1_u16;
    for (byte, added) in block.iter_mut().zip(added.iter()).rev() {
        let [high, low] = u16::from(*byte)
            .wrapping_add(u16::from(*added))
            .wrapping_add(carry)
            .to_be_bytes();
        *byte = low;
        carry = u16::from(high);
    }
}

/// The `length` bytes RFC 8018's PBKDF2 derives from the UTF-8 of
/// `password` and `salt` with `iterations` of HMAC over `hash`.
pub(super) fn pbkdf2(
    hash: Hash,
    password: &str,
    salt: &[u8],
    iterations: u32,
    length: usize,
) -> Zeroizing<Vec<u8>> {
    let derive = match hash {
        Hash::Sha1 => pbkdf2::pbkdf2_hmac::<Sha1>,
        Hash::Sha256 => pbkdf2::pbkdf2_hmac::<Sha256>,
        Hash::Sha384 => pbkdf2::pbkdf2_hmac::<Sha384>,
        Hash::Sha512 => pbkdf2::pbkdf2_hmac::<Sha512>,
    };
    let mut out = Zeroizing::new(vec![0; length]);
    derive(password.as_bytes(), salt, iterations, &mut out);
    out
}

#[cfg(test)]
mod tests;

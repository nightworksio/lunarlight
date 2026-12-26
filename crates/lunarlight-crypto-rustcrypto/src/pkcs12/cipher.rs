//! What a value in a PKCS#12 bundle is encrypted with: AES in CBC, which a
//! bundle written here is, and the two ciphers of RFC 7292's own schemes,
//! which older bundles are.

use aes_gcm::aes::cipher::{Block as BlockOf, BlockCipherDecrypt, KeyInit};
use aes_gcm::aes::{Aes128, Aes192, Aes256};
use des::TdesEde3;
use rc2::Rc2;
use zeroize::{Zeroize as _, Zeroizing};

/// A block cipher, each in CBC with PKCS#7's padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cipher {
    /// AES, under a key of 128, 192 or 256 bits.
    Aes,
    /// Triple DES under three keys, 24 bytes with their parity.
    TripleDes,
    /// RC2, its effective key as long as its key.
    Rc2,
}

impl Cipher {
    /// What `sealed` holds, decrypted under `key` from `iv`, its padding
    /// taken off: nothing where the key or the IV is of a length the cipher
    /// does not take, or the padding is not whole.
    ///
    /// A caller asks only once the bundle's MAC holds, so whoever sees this
    /// refuse a padding knows the password already.
    pub(super) fn opened(self, key: &[u8], iv: &[u8], sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        match (self, key.len()) {
            (Self::Aes, 16) => cbc::<Aes128>(key, iv, sealed),
            (Self::Aes, 24) => cbc::<Aes192>(key, iv, sealed),
            (Self::Aes, _) => cbc::<Aes256>(key, iv, sealed),
            (Self::TripleDes, _) => cbc::<TdesEde3>(key, iv, sealed),
            (Self::Rc2, _) => cbc::<Rc2>(key, iv, sealed),
        }
    }
}

/// What `sealed` holds under the cipher `C` in CBC, decrypted over where a
/// copy of it lies, so that no other copy of the plaintext is made.
fn cbc<C: BlockCipherDecrypt + KeyInit>(
    key: &[u8],
    iv: &[u8],
    sealed: &[u8],
) -> Option<Zeroizing<Vec<u8>>> {
    let cipher = C::new_from_slice(key).ok()?;
    let size = C::block_size();
    if iv.len() != size || !sealed.len().is_multiple_of(size) {
        return None;
    }
    let mut plain = Zeroizing::new(sealed.to_vec());
    let links = [iv].into_iter().chain(sealed.chunks_exact(size));
    for (block, link) in plain.chunks_exact_mut(size).zip(links) {
        let mut held = BlockOf::<C>::default();
        held.copy_from_slice(block);
        cipher.decrypt_block(&mut held);
        for ((byte, opened), link) in block.iter_mut().zip(held.iter()).zip(link) {
            *byte = opened ^ link;
        }
        held.as_mut_slice().zeroize();
    }
    let padding = *plain.last()?;
    let kept = plain.len().checked_sub(usize::from(padding))?;
    let padded = plain.get(kept..)?;
    let whole =
        padding != 0 && usize::from(padding) <= size && padded.iter().all(|byte| *byte == padding);
    if !whole {
        return None;
    }
    plain.truncate(kept);
    Some(plain)
}

#[cfg(test)]
mod tests;

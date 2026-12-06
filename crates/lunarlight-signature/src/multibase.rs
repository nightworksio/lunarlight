//! Bytes written as multibase base58btc, `z` and then Bitcoin's base58, and
//! public keys written as Multikeys, as Data Integrity proofs and their
//! verification methods carry them.

/// Bitcoin's base58 alphabet: the digits and letters but `0`, `O`, `I` and
/// `l`, which a reader mistakes for one another.
const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
/// The multibase prefix of base58btc.
const BASE58BTC: char = 'z';
/// The radix of base58.
const RADIX: u32 = 58;
/// The base58 digits a byte's carry spans once the digits before it took
/// their share: it stays under 256, and 58² is past it.
const CARRY_DIGITS: usize = 2;
/// Base58 characters per thousand bytes, rounded up: log(256) / log(58) is
/// 1.3657.
const CHARACTERS_PER_THOUSAND: usize = 1366;
/// Bytes in the thousand [`CHARACTERS_PER_THOUSAND`] counts by.
const THOUSAND: usize = 1000;

/// `bytes` as multibase base58btc.
#[must_use]
pub fn encode(bytes: &[u8]) -> String {
    let zeros = bytes.iter().take_while(|byte| **byte == 0).count();
    let mut digits: Vec<u8> = Vec::new();
    for byte in bytes.iter().skip(zeros) {
        let mut carry = u32::from(*byte);
        for digit in &mut digits {
            carry = carry.saturating_add(u32::from(*digit) << 8);
            *digit = u8::try_from(carry % RADIX).unwrap_or_default();
            carry /= RADIX;
        }
        for _ in 0..CARRY_DIGITS {
            if carry > 0 {
                digits.push(u8::try_from(carry % RADIX).unwrap_or_default());
                carry /= RADIX;
            }
        }
    }
    let mut out = String::with_capacity(zeros.saturating_add(1).saturating_add(digits.len()));
    out.push(BASE58BTC);
    out.extend(std::iter::repeat_n('1', zeros));
    out.extend(
        digits
            .iter()
            .rev()
            .filter_map(|digit| ALPHABET.get(usize::from(*digit)).map(|&c| char::from(c))),
    );
    out
}

/// The most base58 characters `most` bytes are written with, leading zero
/// bytes included, as each takes one character.
#[must_use]
pub const fn longest(most: usize) -> usize {
    (most.saturating_mul(CHARACTERS_PER_THOUSAND) / THOUSAND).saturating_add(1)
}

/// The bytes the multibase base58btc `text` writes, if it is that and they
/// number at most `most`.
///
/// Text longer than `most` bytes are written with is refused before it is
/// decoded, since decoding takes time growing with the square of its
/// length.
#[must_use]
pub fn decode(text: &str, most: usize) -> Option<Vec<u8>> {
    let written = text.strip_prefix(BASE58BTC)?;
    if written.len() > longest(most) {
        return None;
    }
    let zeros = written.bytes().take_while(|byte| *byte == b'1').count();
    let mut bytes: Vec<u8> = Vec::new();
    for character in written.bytes().skip(zeros) {
        let mut carry = u32::try_from(ALPHABET.iter().position(|c| *c == character)?).ok()?;
        for byte in &mut bytes {
            carry = carry.saturating_add(u32::from(*byte) * RADIX);
            *byte = u8::try_from(carry & 0xff).unwrap_or_default();
            carry >>= 8;
        }
        if carry > 0 {
            bytes.push(u8::try_from(carry).unwrap_or_default());
        }
    }
    let mut out = vec![0; zeros];
    out.extend(bytes.iter().rev());
    (out.len() <= most).then_some(out)
}

/// A kind of public key, as a Multikey names it: the multicodec prefix
/// before the key, and the key's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Codec {
    prefix: &'static [u8],
    length: usize,
}

impl Codec {
    /// An Ed25519 public key: `ed25519-pub` (0xed) as an unsigned varint,
    /// then the key's 32 bytes. Its Multikey starts `z6Mk`.
    pub const ED25519: Self = Self::new(&[0xed, 0x01], 32);

    /// The kind whose Multikey is `prefix`, the multicodec code as an
    /// unsigned varint, and then a key of `length` bytes.
    #[must_use]
    pub const fn new(prefix: &'static [u8], length: usize) -> Self {
        Self { prefix, length }
    }

    /// The bytes a Multikey of this kind decodes to: its prefix, then the
    /// key.
    #[must_use]
    pub const fn decoded_length(self) -> usize {
        self.prefix.len().saturating_add(self.length)
    }

    /// `key` as a Multikey's `publicKeyMultibase`, where it is a key of
    /// this kind's length.
    #[must_use]
    pub fn write(self, key: &[u8]) -> Option<String> {
        (key.len() == self.length).then(|| encode(&[self.prefix, key].concat()))
    }

    /// The key a Multikey's `publicKeyMultibase` `text` writes, where it is
    /// a key of this kind.
    #[must_use]
    pub fn read(self, text: &str) -> Option<Vec<u8>> {
        decode(text, self.decoded_length())?
            .strip_prefix(self.prefix)
            .filter(|key| key.len() == self.length)
            .map(<[u8]>::to_vec)
    }
}

#[cfg(test)]
mod tests;

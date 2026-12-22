//! Percent-encoding, as RFC 3986 writes it (section 2.1): a byte that a
//! part of a URL may not hold as it is, written as `%` and two hexadecimal
//! digits.
//!
//! One encoder and one decoder over bytes, so that every part of a URL is
//! written and read alike. [`encode`] keeps the bytes a [`Kept`] set names
//! and escapes every other, in upper-case hex as RFC 3986 asks of a
//! producer, and [`form`] writes a value as a form does, a space as `+`.
//! [`decode`] is lenient, for a text a service wrote, and reads a `%` that
//! is no escape as itself. It does not read `+` as a space: that is a
//! form's rule, not a URL's.
//!
//! [`write_escape`] and [`unescape`] are the one escape written and read,
//! for an encoder whose rule of what to escape is its own, as the URL
//! Standard's sets and a crawler's normal form are, and for a decoder that
//! refuses what [`decode`] reads as itself.

use crate::hex::hex_digit;

/// The digits an escape is written in: upper case, as RFC 3986 asks of a
/// producer (section 2.1).
const DIGITS: &[u8; 16] = b"0123456789ABCDEF";

/// What starts an escape.
const PERCENT: u8 = b'%';

/// The ASCII letters and digits, which every set keeps.
const ALPHANUMERICS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// The ASCII bytes an encoding keeps as they are; every other byte, and
/// every byte past ASCII, is escaped.
///
/// The unreserved characters (RFC 3986, section 2.3: letters, digits and
/// `-._~`) mean the same escaped or not, so a set that keeps only them
/// writes a value that is read as nothing but itself, whatever part of a
/// URL it stands in. A set that keeps more, a `/` for a path written whole,
/// says so where it is made.
///
/// A set that keeps `%` is for a text that is escaped already, such as a
/// link a service wrote: a `%` that starts an escape, two hexadecimal
/// digits after it, is kept with them, so the escape is not escaped again,
/// and a `%` that starts none is escaped as `%25`, so what is written is
/// still a URL that reads back as the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kept(u128);

impl Kept {
    /// The unreserved characters alone: ASCII letters, digits and `-._~`.
    pub const UNRESERVED: Self = Self(0).with(b"-._~").with(ALPHANUMERICS);

    /// What a form keeps, as the WHATWG URL standard writes
    /// `application/x-www-form-urlencoded`: ASCII letters, digits and
    /// `*-._`, and not `~`. A form writes a space as `+`, which is the
    /// caller's to do: the encoder escapes it.
    pub const FORM: Self = Self(0).with(b"*-._").with(ALPHANUMERICS);

    /// The set with `bytes` kept as well. A byte past ASCII cannot be kept,
    /// as it is no character of a URL, and is passed over. A `%` is kept
    /// only where it starts an escape, as the set says.
    #[must_use]
    pub const fn with(self, bytes: &[u8]) -> Self {
        let mut mask = self.0;
        let mut rest = bytes;
        while let [byte, more @ ..] = rest {
            mask |= bit(*byte);
            rest = more;
        }
        Self(mask)
    }

    /// Whether `byte` is written as it is. A `%` the set keeps is written
    /// as it is only where it starts an escape, as [`encode`] reads it.
    #[must_use]
    pub const fn keeps(self, byte: u8) -> bool {
        self.0 & bit(byte) != 0
    }
}

/// The bit of the set that stands for `byte`, none for a byte past ASCII:
/// the set has a bit for each of the 128 ASCII bytes, and a shift past
/// them is none.
const fn bit(byte: u8) -> u128 {
    match 1u128.checked_shl(byte as u32) {
        Some(bit) => bit,
        None => 0,
    }
}

/// `bytes` with every byte `kept` does not keep written as `%` and two
/// upper-case hexadecimal digits.
///
/// Where `kept` keeps `%`, an escape already in `bytes` is written as it
/// is, its digits in the case they are in, and a `%` that starts no escape
/// is written `%25`.
#[must_use]
pub fn encode(bytes: &[u8], kept: Kept) -> String {
    let mut encoded = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        if byte == PERCENT {
            if kept.keeps(PERCENT)
                && let [high, low, more @ ..] = after
                && hex_digit(*high).is_some()
                && hex_digit(*low).is_some()
            {
                encoded.extend(['%', char::from(*high), char::from(*low)]);
                rest = more;
                continue;
            }
        } else if kept.keeps(byte) {
            encoded.push(char::from(byte));
            continue;
        }
        write_escape(&mut encoded, byte);
    }
    encoded
}

/// `byte` written after what `written` holds as `%` and two upper-case
/// hexadecimal digits: the one escape [`encode`] writes, for an encoder
/// that chooses what to escape by a rule of its own.
pub fn write_escape(written: &mut String, byte: u8) {
    written.push('%');
    for nibble in [byte >> 4, byte & 0x0F] {
        let digit = DIGITS.get(usize::from(nibble)).copied().unwrap_or(b'0');
        written.push(char::from(digit));
    }
}

/// `bytes` as a form writes a value, as the WHATWG URL standard writes
/// `application/x-www-form-urlencoded`: what [`Kept::FORM`] keeps as it
/// is, a space as `+`, and every other byte escaped, a `+` among them.
#[must_use]
pub fn form(bytes: &[u8]) -> String {
    bytes
        .split(|byte| *byte == b' ')
        .map(|part| encode(part, Kept::FORM))
        .collect::<Vec<_>>()
        .join("+")
}

/// The bytes `text` writes, each `%` and two hexadecimal digits, in either
/// case, read as the byte they name and anything else as itself.
///
/// Lenient: a `%` without two hexadecimal digits after it is a `%`, as a
/// browser and most servers read it, so a text a service wrote is read
/// however it was written. What it decodes to is bytes, which need be no
/// UTF-8, and so may `text` be: a text that is searched for an escaped
/// secret is read as the bytes it is.
#[must_use]
pub fn decode(text: &(impl AsRef<[u8]> + ?Sized)) -> Vec<u8> {
    let mut rest = text.as_ref();
    let mut bytes = Vec::with_capacity(rest.len());
    while let Some((&byte, after)) = rest.split_first() {
        let (named, more) = unescape(rest).unwrap_or((byte, after));
        bytes.push(named);
        rest = more;
    }
    bytes
}

/// The byte the escape `bytes` starts with names, and what follows the
/// escape: nothing where `bytes` does not start with a `%` and two
/// hexadecimal digits, in either case. The one escape [`decode`] reads,
/// for a decoder that says for itself what a `%` that starts none is.
#[must_use]
pub fn unescape(bytes: &[u8]) -> Option<(u8, &[u8])> {
    match bytes {
        [PERCENT, high, low, more @ ..] => {
            let named = hex_digit(*high)?
                .checked_mul(16)?
                .checked_add(hex_digit(*low)?)?;
            Some((named, more))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;

//! Percent-encoding, as RFC 3986 writes it (section 2.1): a byte that a
//! part of a URL may not hold as it is, written as `%` and two hexadecimal
//! digits.
//!
//! One encoder and two decoders, so that every part of a URL is written and
//! read alike. [`encode`] keeps the bytes a [`Kept`] set names and escapes
//! every other, in upper-case hex as RFC 3986 asks of a producer, and
//! [`form`] writes a value as a form does, a space as `+`.
//! [`decode`] is lenient, for a text a service wrote, and reads a `%` that
//! is no escape as itself; [`decode_text`] is strict, for a text that has
//! to mean one thing, and refuses that `%` and bytes that are no UTF-8.
//! Neither reads `+` as a space: that is a form's rule, not a URL's.

use std::fmt;

/// The digits an escape is written in: upper case, as RFC 3986 asks of a
/// producer (section 2.1).
const DIGITS: &[u8; 16] = b"0123456789ABCDEF";

/// What starts an escape.
const PERCENT: u8 = b'%';

/// The ASCII bytes an encoding keeps as they are; every other byte, and
/// every byte past ASCII, is escaped.
///
/// The unreserved characters (RFC 3986, section 2.3: letters, digits and
/// `-._~`) mean the same escaped or not, so a set that keeps only them
/// writes a value that is read as nothing but itself, whatever part of a
/// URL it stands in. A set that keeps more, a `/` for a path written whole,
/// says so where it is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kept(u128);

impl Kept {
    /// The unreserved characters alone: ASCII letters, digits and `-._~`.
    pub const UNRESERVED: Self = Self(0).with(b"-._~").with_alphanumerics();

    /// What a form keeps, as the WHATWG URL standard writes
    /// `application/x-www-form-urlencoded`: ASCII letters, digits and
    /// `*-._`, and not `~`. A form writes a space as `+`, which is the
    /// caller's to do: the encoder escapes it.
    pub const FORM: Self = Self(0).with(b"*-._").with_alphanumerics();

    /// The set with `bytes` kept as well. A byte past ASCII cannot be kept,
    /// as it is no character of a URL, and is passed over; so is `%`, which
    /// would read as the start of an escape.
    #[must_use]
    pub const fn with(self, bytes: &[u8]) -> Self {
        let mut mask = self.0;
        let mut rest = bytes;
        while let [byte, more @ ..] = rest {
            if *byte != PERCENT {
                mask |= bit(*byte);
            }
            rest = more;
        }
        Self(mask)
    }

    /// The set with every ASCII letter and digit kept as well.
    const fn with_alphanumerics(self) -> Self {
        self.with(b"0123456789")
            .with(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ")
            .with(b"abcdefghijklmnopqrstuvwxyz")
    }

    /// Whether `byte` is written as it is.
    #[must_use]
    pub const fn keeps(self, byte: u8) -> bool {
        self.0 & bit(byte) != 0
    }
}

/// The bit of the set that stands for `byte`, none for a byte past ASCII.
const fn bit(byte: u8) -> u128 {
    match 1u128.checked_shl(byte as u32) {
        Some(bit) if byte.is_ascii() => bit,
        _ => 0,
    }
}

/// `bytes` with every byte `kept` does not keep written as `%` and two
/// upper-case hexadecimal digits.
#[must_use]
pub fn encode(bytes: &[u8], kept: Kept) -> String {
    let mut encoded = String::with_capacity(bytes.len());
    for &byte in bytes {
        if kept.keeps(byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            for nibble in [byte >> 4, byte & 0x0F] {
                let digit = DIGITS.get(usize::from(nibble)).copied().unwrap_or(b'0');
                encoded.push(char::from(digit));
            }
        }
    }
    encoded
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
        let (named, more) = escaped(byte, after).unwrap_or((byte, after));
        bytes.push(named);
        rest = more;
    }
    bytes
}

/// The text `text` writes, each `%` and two hexadecimal digits, in either
/// case, read as the byte they name.
///
/// Strict, for a value that has to mean one thing, such as one a path
/// template matched: a `%` that starts no escape is refused rather than
/// read as itself, and so are bytes that are no UTF-8, rather than taken
/// in part or replaced.
///
/// # Errors
///
/// [`PercentError`], of the kind [`PercentKind::Escape`] at a `%` without
/// two hexadecimal digits after it, or [`PercentKind::Text`] at the first
/// byte of the text whose decoding is no UTF-8.
pub fn decode_text(text: &str) -> Result<String, PercentError> {
    let mut bytes = Vec::with_capacity(text.len());
    // Where in `text` each decoded byte was written, to name the place of a
    // byte that is no UTF-8 in the text that was handed over.
    let mut places = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let at = text.len().saturating_sub(rest.len());
        places.push(at);
        match escaped(byte, after) {
            Some((named, more)) => {
                bytes.push(named);
                rest = more;
            }
            None if byte == PERCENT => return Err(PercentError::new(PercentKind::Escape, at)),
            None => {
                bytes.push(byte);
                rest = after;
            }
        }
    }
    String::from_utf8(bytes).map_err(|refused| {
        let first = refused.utf8_error().valid_up_to();
        let at = places.get(first).copied().unwrap_or(text.len());
        PercentError::new(PercentKind::Text, at)
    })
}

/// The byte `byte` and what follows it name, and what follows the escape,
/// where `byte` is a `%` and two hexadecimal digits follow it.
fn escaped(byte: u8, after: &[u8]) -> Option<(u8, &[u8])> {
    match after {
        [high, low, more @ ..] if byte == PERCENT => {
            let named = hex(*high)?.checked_mul(16)?.checked_add(hex(*low)?)?;
            Some((named, more))
        }
        _ => None,
    }
}

/// The value of the hexadecimal digit `digit`, in either case.
const fn hex(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => digit.checked_sub(b'0'),
        b'a'..=b'f' => digit.checked_sub(b'a' - 10),
        b'A'..=b'F' => digit.checked_sub(b'A' - 10),
        _ => None,
    }
}

/// What makes a text unreadable to [`decode_text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PercentKind {
    /// A `%` without two hexadecimal digits after it.
    Escape,
    /// What the text decodes to is no UTF-8.
    Text,
}

impl PercentKind {
    /// The kind's name, in `snake_case`: the same in every language, and
    /// what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Escape => "escape",
            Self::Text => "text",
        }
    }
}

impl fmt::Display for PercentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Escape => "a `%` is not followed by two hexadecimal digits",
            Self::Text => "what the text decodes to is not UTF-8",
        })
    }
}

/// Why a text could not be decoded, and where.
///
/// It holds the place and never the text: a value in a URL may be a
/// credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PercentError {
    kind: PercentKind,
    at: usize,
}

impl PercentError {
    /// The error of `kind` at the byte `at`.
    const fn new(kind: PercentKind, at: usize) -> Self {
        Self { kind, at }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> PercentKind {
        self.kind
    }

    /// The kind's name, as [`PercentKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The byte of the text the fault is at, the first being 0: the `%`
    /// that starts no escape, or where the bytes that are no UTF-8 are
    /// written, the `%` of an escape among them.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl fmt::Display for PercentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, at byte {}", self.kind, self.at)
    }
}

impl std::error::Error for PercentError {}

#[cfg(test)]
mod tests;

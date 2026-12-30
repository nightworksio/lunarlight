//! The `Idempotency-Key` a request carries, so that a service that
//! receives it twice carries it out once (the IETF's
//! draft-ietf-httpapi-idempotency-key-header).
//!
//! A key names one attempt at a change: a caller that sends the request
//! again, because the first went unanswered, sends the same key, and one
//! that means a second change makes a new one. It is no credential: it
//! proves nothing about who sends it, and a service holds it beside the
//! caller's own credential, so it is shown wherever a request is.

use std::fmt;

use crate::field;
use crate::headers::Headers;
use lunarlight_encoding::{encode_hex, hex_digit as hex};

/// The header a key travels in.
pub const HEADER: &str = "Idempotency-Key";

/// The most bytes of a key. Services cap theirs at 255 or less, and a
/// random one is 36.
pub const MOST_BYTES: usize = 255;

/// The name of one attempt at a change, as an `Idempotency-Key` carries
/// it.
///
/// It is printable ASCII and spaces, with no space at either end and no
/// `"` first, so that it cannot end the header it travels in, and every
/// service reads it as it was written: a control character would end the
/// header early and start another, a byte past ASCII is read differently
/// by each stack, a space at an end is trimmed by some and kept by others,
/// and a key written bare that starts with a quote is read as a quoted
/// string, `"abc"` as `abc`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    /// `key`, checked.
    ///
    /// # Errors
    ///
    /// [`IdempotencyKeyError`] where the key is empty, longer than
    /// [`MOST_BYTES`], or holds a byte that is not printable ASCII or a
    /// space, a space at an end or a `"` first, naming the byte it is at.
    pub fn new(key: &str) -> Result<Self, IdempotencyKeyError> {
        if key.is_empty() {
            return Err(IdempotencyKeyError::new(IdempotencyKeyKind::Empty, 0));
        }
        if key.len() > MOST_BYTES {
            return Err(IdempotencyKeyError::new(
                IdempotencyKeyKind::TooLong,
                MOST_BYTES,
            ));
        }
        // A key written bare that starts with a quote is read as a quoted
        // string; every other byte is held to what a header carries.
        let refused = if key.starts_with('"') {
            Some(0)
        } else {
            field::unwritten(key)
        };
        match refused {
            Some(at) => Err(IdempotencyKeyError::new(IdempotencyKeyKind::Character, at)),
            None => Ok(Self(key.to_owned())),
        }
    }

    /// A key made of `bytes` drawn at random, written as a version 4 UUID
    /// (RFC 9562, section 5.4): the form every service takes, and one that
    /// two attempts never share. The bits a UUID spends on its version and
    /// its variant are set, so 122 of the 128 are the draw's.
    #[must_use]
    pub fn from_random(bytes: [u8; 16]) -> Self {
        let mut bytes = bytes;
        // Each byte's marked bits are set, and then those of them the mark
        // leaves clear are cleared: the version is `0100`, the variant `10`.
        if let Some(version) = bytes.get_mut(6) {
            *version = (*version | 0xF0) & 0x4F;
        }
        if let Some(variant) = bytes.get_mut(8) {
            *variant = (*variant | 0xC0) & 0xBF;
        }
        Self(uuid_text(&bytes))
    }

    /// The key `headers` carry, as a service reads it: the one
    /// `Idempotency-Key` field, written bare or as the structured-field
    /// string the draft writes (`"…"`, a `\` before a `"` or a `\`), and a
    /// key once it is unquoted. Nothing where there is none, where there
    /// are two, as which one is meant cannot be told, or where it is no key.
    #[must_use]
    pub fn read(headers: &Headers) -> Option<Self> {
        let mut sent = headers.all(HEADER);
        let value = sent.next()?.expose();
        if sent.next().is_some() {
            return None;
        }
        let value = value.trim_matches([' ', '\t']);
        match value.strip_prefix('"') {
            Some(quoted) => Self::new(&unquoted(quoted)?).ok(),
            None => Self::new(value).ok(),
        }
    }

    /// The key, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The key as its header writes it: bare, as every service reads it.
impl fmt::Display for IdempotencyKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether each request to a route names itself by an `Idempotency-Key`,
/// where the route is one whose work is done once for each key: what a
/// server says of the route, and what a description of it tells a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keyed {
    /// Each does: one that names no key is refused.
    Required,
    /// Each may: one that names no key is carried out each time it is sent.
    Optional,
}

/// Whether `text` is a UUID (or GUID) in its hyphenated form: five groups
/// of 8, 4, 4, 4 and 12 hexadecimal digits, in either case. It checks the
/// shape alone, as services that mint their ids as UUIDs write them, and no
/// version or variant, which a vendor's own ids do not always keep.
#[must_use]
pub fn is_uuid(text: &str) -> bool {
    let mut groups = text.split('-');
    [8, 4, 4, 4, 12].into_iter().all(|length| {
        groups.next().is_some_and(|group| {
            group.len() == length && group.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    }) && groups.next().is_none()
}

/// Where the text of a UUID has its hyphens: before the bytes at 4, 6, 8
/// and 10, whose two digits start at twice that.
const HYPHENS: [usize; 4] = [8, 12, 16, 20];

/// `bytes` as the text of a UUID: five groups of 8, 4, 4, 4 and 12
/// hexadecimal digits, in lower case, as RFC 9562 has a UUID written. It
/// is the one text [`uuid_bytes`] reads back to `bytes` and that is
/// written by no one in another case.
#[must_use]
pub fn uuid_text(bytes: &[u8; 16]) -> String {
    let mut text = String::with_capacity(36);
    for (at, digit) in encode_hex(bytes).char_indices() {
        if HYPHENS.contains(&at) {
            text.push('-');
        }
        text.push(digit);
    }
    text
}

/// The 16 bytes the text of a UUID writes, where it is one as
/// [`is_uuid`] reads it, in either case. A caller that keeps one spelling
/// of each value compares the text with [`uuid_text`] of what this reads.
#[must_use]
pub fn uuid_bytes(text: &str) -> Option<[u8; 16]> {
    if !is_uuid(text) {
        return None;
    }
    let mut digits = text.bytes().filter(|byte| *byte != b'-');
    let mut bytes = [0; 16];
    for byte in &mut bytes {
        let high = hex(digits.next()?)?;
        let low = hex(digits.next()?)?;
        *byte = high.checked_mul(16)?.checked_add(low)?;
    }
    Some(bytes)
}

/// The rest of a structured-field string after its opening quote, its
/// escapes undone, where it is closed at its end (RFC 9651, section
/// 4.2.5): a `\` stands only before a `"` or a `\`.
fn unquoted(quoted: &str) -> Option<String> {
    let mut text = String::with_capacity(quoted.len());
    let mut chars = quoted.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return chars.as_str().is_empty().then_some(text),
            '\\' => match chars.next()? {
                escaped @ ('"' | '\\') => text.push(escaped),
                _ => return None,
            },
            c => text.push(c),
        }
    }
    None
}

/// What makes a text no idempotency key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IdempotencyKeyKind {
    /// It is empty.
    Empty,
    /// It is longer than [`MOST_BYTES`].
    TooLong,
    /// It holds a byte that is not printable ASCII or a space, a space at
    /// an end, or a `"` first.
    Character,
}

impl IdempotencyKeyKind {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::Character => "character",
        }
    }
}

impl fmt::Display for IdempotencyKeyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "an idempotency key is not empty",
            Self::TooLong => "an idempotency key is at most 255 bytes",
            Self::Character => {
                "an idempotency key is printable ASCII and spaces, with no space at an end and no `\"` first"
            }
        })
    }
}

/// Why a text is no idempotency key, and the byte it is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IdempotencyKeyError {
    kind: IdempotencyKeyKind,
    at: usize,
}

impl IdempotencyKeyError {
    /// The error of `kind` at the byte `at`.
    const fn new(kind: IdempotencyKeyKind, at: usize) -> Self {
        Self { kind, at }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> IdempotencyKeyKind {
        self.kind
    }

    /// The kind's name, as [`IdempotencyKeyKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The byte of the text the fault is at, the first being 0: the byte
    /// that is refused, the first past the bound, or 0 for an empty text.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl fmt::Display for IdempotencyKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, at byte {}", self.kind, self.at)
    }
}

impl std::error::Error for IdempotencyKeyError {}

#[cfg(test)]
mod tests;

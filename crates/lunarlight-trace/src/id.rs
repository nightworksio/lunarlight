//! The ids a trace and a span are known by, drawn from the host's random
//! bytes and written as W3C Trace Context writes them.

use std::fmt;

use lunarlight_rand::{Random, RandomError};

/// The id of a trace: sixteen bytes, not all of them zero, written as 32
/// hexadecimal digits in lower case.
///
/// Every span of a trace carries it, whichever service made the span, so
/// a collector puts them together by it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TraceId([u8; 16]);

impl TraceId {
    /// The id of `bytes`; none where every byte is zero, which W3C Trace
    /// Context holds to be no id.
    #[must_use]
    pub fn from_bytes(bytes: [u8; 16]) -> Option<Self> {
        (bytes != [0; 16]).then_some(Self(bytes))
    }

    /// The id `text` writes: 32 hexadecimal digits in lower case, not all
    /// of them zero.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        Self::from_bytes(lower_hex(text)?)
    }

    /// Its bytes.
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 16] {
        self.0
    }

    /// An id of sixteen bytes drawn from `random`.
    ///
    /// # Errors
    ///
    /// Where the host gives no random bytes.
    pub fn drawn(random: &(impl Random + ?Sized)) -> Result<Self, RandomError> {
        drawn(random).map(Self)
    }
}

/// The id of a span: eight bytes, not all of them zero, written as 16
/// hexadecimal digits in lower case.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpanId([u8; 8]);

impl SpanId {
    /// The id of `bytes`; none where every byte is zero, which W3C Trace
    /// Context holds to be no id.
    #[must_use]
    pub fn from_bytes(bytes: [u8; 8]) -> Option<Self> {
        (bytes != [0; 8]).then_some(Self(bytes))
    }

    /// The id `text` writes: 16 hexadecimal digits in lower case, not all
    /// of them zero.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        Self::from_bytes(lower_hex(text)?)
    }

    /// Its bytes.
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 8] {
        self.0
    }

    /// An id of eight bytes drawn from `random`.
    ///
    /// # Errors
    ///
    /// Where the host gives no random bytes.
    pub fn drawn(random: &(impl Random + ?Sized)) -> Result<Self, RandomError> {
        drawn(random).map(Self)
    }
}

/// Its digits, as a trace context writes them.
impl fmt::Display for TraceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_hex(f, &self.0)
    }
}

/// Its digits: an id is no secret, and a person reading a log looks a
/// trace up by it.
impl fmt::Debug for TraceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TraceId({self})")
    }
}

/// Its digits, as a trace context writes them.
impl fmt::Display for SpanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_hex(f, &self.0)
    }
}

/// Its digits: an id is no secret.
impl fmt::Debug for SpanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SpanId({self})")
    }
}

/// The digits of each byte of `bytes`, two to a byte, in lower case.
fn write_hex(f: &mut fmt::Formatter<'_>, bytes: &[u8]) -> fmt::Result {
    bytes.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
}

/// Whether `text` is hexadecimal digits in lower case and nothing else, as
/// W3C Trace Context writes every field of a `traceparent`.
pub(crate) fn is_lower_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The `N` bytes `text` writes in hexadecimal digits in lower case, two to
/// a byte; none where it writes any other number of bytes, or anything
/// else.
fn lower_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N.checked_mul(2)? || !is_lower_hex(text) {
        return None;
    }
    let mut bytes = [0; N];
    let (pairs, _) = text.as_bytes().as_chunks::<2>();
    for (byte, pair) in bytes.iter_mut().zip(pairs) {
        let pair = std::str::from_utf8(pair).ok()?;
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(bytes)
}

/// `N` bytes drawn from `random`, of which the last is one where all of
/// them were zero: an id that is none would be read as no id at all, and
/// the chance of drawing it is too small to draw again for.
fn drawn<const N: usize>(random: &(impl Random + ?Sized)) -> Result<[u8; N], RandomError> {
    let mut bytes = [0; N];
    random.fill(&mut bytes)?;
    if bytes == [0; N]
        && let Some(last) = bytes.last_mut()
    {
        *last = 1;
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;

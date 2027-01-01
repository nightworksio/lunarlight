//! Percent-encoding, as RFC 3986 writes it (section 2.1): a byte that a
//! part of a URL may not hold as it is, written as `%` and two hexadecimal
//! digits.
//!
//! The encoder, the set of bytes it keeps and the lenient decoder are
//! `lunarlight-encoding`'s, in the layer below, where every component that
//! writes a part of a URL reads and writes them:
//! [`encode`](lunarlight_encoding::percent::encode) keeps the bytes a
//! [`Kept`](lunarlight_encoding::percent::Kept) set names and escapes every
//! other, in upper-case hex as RFC 3986 asks of a producer, and
//! [`decode`](lunarlight_encoding::percent::decode) is lenient, for a text a
//! service wrote, and reads a `%` that is no escape as itself. Here is the
//! strict decoder beside them, which reads each escape as they do:
//! [`decode_text`] is for a text that has to mean one thing, and refuses that
//! `%` and bytes that are no UTF-8. Neither reads `+` as a space: that is a
//! form's rule, not a URL's.

use std::fmt;

use lunarlight_encoding::percent::unescape;

/// What starts an escape.
const PERCENT: u8 = b'%';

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
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        match unescape(rest) {
            Some((named, more)) => {
                bytes.push(named);
                rest = more;
            }
            None if byte == PERCENT => {
                let at = text.len().saturating_sub(rest.len());
                return Err(PercentError::new(PercentKind::Escape, at));
            }
            None => {
                bytes.push(byte);
                rest = after;
            }
        }
    }
    String::from_utf8(bytes).map_err(|refused| {
        let first = refused.utf8_error().valid_up_to();
        PercentError::new(PercentKind::Text, written_at(text, first))
    })
}

/// Where in `text` the byte it decodes to after `decoded` others is
/// written. It is looked for only once a text is refused, so that one that
/// is read keeps no place for each of its bytes.
fn written_at(text: &str, decoded: usize) -> usize {
    let rest = (0..decoded).fold(text.as_bytes(), |rest, _| match unescape(rest) {
        Some((_, more)) => more,
        None => rest.get(1..).unwrap_or_default(),
    });
    text.len().saturating_sub(rest.len())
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

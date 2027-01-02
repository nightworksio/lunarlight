//! What reading a message in any of the syntaxes needs: its bounds, the
//! placeholders found so far, and the places it is read at.

use super::{MOST_BYTES, MOST_PLACEHOLDERS, Placeholder, PlaceholderErrorKind};
use crate::Span;

/// What the reading of a message gives: what it found, or why it is
/// refused, which the function a caller called places on its line.
pub(super) type Read<T> = Result<T, Refused>;

/// Why a message is refused, and the bytes that is about.
#[derive(Debug)]
pub(super) struct Refused {
    pub(super) reason: PlaceholderErrorKind,
    pub(super) span: Span,
}

/// The error `reason` at `span`.
pub(super) fn refused<T>(reason: PlaceholderErrorKind, span: Span) -> Read<T> {
    Err(Refused { reason, span })
}

/// Refuses a message longer than [`MOST_BYTES`] before any of it is read.
pub(super) fn bounded(text: &str) -> Read<()> {
    if text.len() > MOST_BYTES {
        return refused(PlaceholderErrorKind::TooLong, 0..text.len());
    }
    Ok(())
}

/// The place `bytes` after `at`. Both are within a message no longer than
/// [`MOST_BYTES`], so the sum is far from `usize::MAX`.
pub(super) fn after(at: usize, bytes: usize) -> usize {
    at.saturating_add(bytes)
}

/// The byte at `at`, where the text has one.
pub(super) fn byte(text: &str, at: usize) -> Option<u8> {
    text.as_bytes().get(at).copied()
}

/// Where the character at `at` ends, so that a span that takes it in lies
/// on the boundaries of characters. `at` itself where there is none.
pub(super) fn char_end(text: &str, at: usize) -> usize {
    let width = text
        .get(at..)
        .and_then(|rest| rest.chars().next())
        .map_or(0, char::len_utf8);
    after(at, width)
}

/// Where the run of bytes from `at` that are `wanted` ends.
pub(super) fn run(text: &str, at: usize, wanted: impl Fn(u8) -> bool) -> usize {
    let rest = text.as_bytes().get(at..).unwrap_or_default();
    after(at, rest.iter().take_while(|&&next| wanted(next)).count())
}

/// Where the `close` is that closes a bracket opened just before `from`,
/// within `to`, each `open` between opening one more: the one way the
/// syntaxes here pair their brackets. The brackets are ASCII, so no byte of
/// another character is taken for one.
pub(super) fn closing(text: &str, from: usize, to: usize, [open, close]: [u8; 2]) -> Option<usize> {
    let mut depth = 1_usize;
    for (offset, next) in text.as_bytes().get(from..to)?.iter().enumerate() {
        if *next == open {
            depth = after(depth, 1);
        } else if *next == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(after(from, offset));
            }
        }
    }
    None
}

/// The argument the digits of `span` in `text` name, which is at most
/// [`MOST_PLACEHOLDERS`]. `placeholder` is the span of the placeholder they
/// are in, which a refusal is about.
pub(super) fn position(text: &str, digits: Span, placeholder: Span) -> Read<usize> {
    text.get(digits)
        .and_then(|digits| digits.parse::<usize>().ok())
        .filter(|number| *number <= MOST_PLACEHOLDERS)
        .map_or_else(|| refused(PlaceholderErrorKind::TooLarge, placeholder), Ok)
}

/// The text of `span`, which lies within `text` on the boundaries of its
/// characters wherever it is asked for.
pub(super) fn slice(text: &str, span: Span) -> &str {
    text.get(span).unwrap_or_default()
}

/// The placeholders found so far, never more than [`MOST_PLACEHOLDERS`].
#[derive(Default)]
pub(super) struct Found {
    pub(super) placeholders: Vec<Placeholder>,
}

impl Found {
    /// Adds a placeholder, or refuses the one past the bound.
    pub(super) fn push(&mut self, placeholder: Placeholder) -> Read<()> {
        if self.placeholders.len() >= MOST_PLACEHOLDERS {
            return refused(PlaceholderErrorKind::TooMany, placeholder.span);
        }
        self.placeholders.push(placeholder);
        Ok(())
    }
}

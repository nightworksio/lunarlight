//! Markdown written whatever it holds. Where the profile refuses to read
//! it, the whole text is written as itself, as [`Profile::literal`] writes
//! a text, and cut where it has to be: a caller that has to send
//! something always has something to send, and is told why it is not the
//! Markdown it was given.
//!
//! A refused text is cut as text, never read again: each part is the
//! longest run of the text that fits, ended at a line's end where the run
//! holds one, else before a word, else between two graphemes, else between
//! two characters. A character no part holds is a part of its own. Each
//! run is found by doubling, then halving, its length, so a part costs
//! what writing it once for each binary digit of its length does, and the
//! text is read from start to end once.

use unicode_segmentation::GraphemeCursor;

use super::chunk::{self, Fits};
use super::profile::{LastResort, Message, Part, Profile};
use crate::Error;

/// What was written for a text, and why it was written as itself where
/// its Markdown was refused.
///
/// ```
/// use lunarlight_markdown::chat::{Escape, Links, Profile};
///
/// let profile = Profile::new(Escape::Backslash, Links::Bracketed).emphasis("*");
/// let read = profile.convert_or_literal("an *emphasised* word");
/// assert_eq!(read.written().body(), "an *emphasised* word");
/// assert!(read.refused().is_none());
///
/// // A list item that starts where another list's fence is still open is
/// // Markdown the parser cannot read, so the text is shown as it is.
/// let shown = profile.convert_or_literal("1. ~~~\n- *a*");
/// assert_eq!(shown.written().body(), "1\\. \\~\\~\\~\n\\- \\*a\\*");
/// assert_eq!(shown.refused().map(|why| why.kind()), Some("open_block"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written<T> {
    written: T,
    refused: Option<Error>,
}

impl<T> Written<T> {
    /// What was written: the Markdown in the profile's markup, or, where it
    /// was refused, the text shown as it is.
    #[must_use]
    pub const fn written(&self) -> &T {
        &self.written
    }

    /// What was written, for a caller that keeps it.
    #[must_use]
    pub fn into_written(self) -> T {
        self.written
    }

    /// Why the Markdown was refused, where it was, and the text was written
    /// as itself: what [`Profile::convert`] refuses it for. Nothing where
    /// the Markdown was written as Markdown.
    #[must_use]
    pub const fn refused(&self) -> Option<&Error> {
        self.refused.as_ref()
    }
}

/// `markdown` as one message for `profile`, or as itself where it is
/// refused.
pub(crate) fn convert(profile: &Profile, markdown: &str) -> Written<Message> {
    match profile.convert(markdown) {
        Ok(written) => Written {
            written,
            refused: None,
        },
        Err(refused) => Written {
            written: profile.literal(markdown),
            refused: Some(refused),
        },
    }
}

/// `markdown` cut for `profile` into parts that `fits` holds for, every
/// piece no part holds cut as a last resort, or, where it is refused,
/// written as itself and cut as text.
pub(crate) fn chunk(profile: &Profile, markdown: &str, fits: Fits<'_>) -> Written<Vec<Message>> {
    let cutting = profile.clone().last_resort(LastResort::Cut);
    match chunk::chunk(&cutting, markdown, fits, None) {
        Ok(written) => Written {
            written,
            refused: None,
        },
        Err(refused) => Written {
            written: literal(profile, markdown, fits),
            refused: Some(refused),
        },
    }
}

/// What is taken off the edges of a part: what its reader would not see
/// there.
const EDGES: [char; 4] = [' ', '\t', '\r', '\n'];

/// `text` shown as it is for `profile`, cut into parts that `fits` holds
/// for, each the longest run that fits, cut at the coarsest place it can.
/// There is always at least one part.
fn literal(profile: &Profile, text: &str, fits: Fits<'_>) -> Vec<Message> {
    let mut parts = Vec::new();
    let mut rest = text.trim_start_matches(EDGES);
    while !rest.is_empty() {
        let part = if parts.is_empty() {
            Part::First
        } else {
            Part::Later
        };
        let end = cut(profile, rest, part, fits);
        let (run, after) = rest.split_at_checked(end).unwrap_or((rest, ""));
        parts.push(profile.literal(run.trim_end_matches(EDGES)));
        rest = after.trim_start_matches(EDGES);
    }
    if parts.is_empty() {
        parts.push(profile.literal(""));
    }
    parts
}

/// Where the part of `rest` that is `part` ends, in bytes: the end of the
/// longest run that fits, moved back to the last line's end in it, else to
/// the start of its last word, else to the last grapheme's end, and kept
/// where none of those is. Never before the end of the first character, so
/// a character no part holds is a part of its own. `rest` starts with
/// something its reader sees.
fn cut(profile: &Profile, rest: &str, part: Part, fits: Fits<'_>) -> usize {
    let holds = |bytes: usize| {
        let run = rest
            .get(..rest.floor_char_boundary(bytes))
            .unwrap_or_default();
        fits(&profile.literal(run.trim_end_matches(EDGES)), part)
    };
    let longest = rest.floor_char_boundary(chunk::longest(rest.len(), &holds));
    if longest == rest.len() {
        return longest;
    }
    if longest == 0 {
        return rest.ceil_char_boundary(1);
    }
    let bytes = rest.as_bytes();
    let before = |at: usize| at.checked_sub(1).and_then(|at| bytes.get(at)).copied();
    let places = (1..=longest).rev();
    let line = places.clone().find(|&at| before(at) == Some(b'\n'));
    let word = || {
        places
            .clone()
            .find(|&at| before(at) == Some(b' ') && bytes.get(at) != Some(&b' '))
    };
    line.or_else(word)
        .or_else(|| grapheme(rest, longest))
        .unwrap_or(longest)
}

/// The last place in `text` at or before `at`, and after its start, that
/// is between two graphemes.
fn grapheme(text: &str, at: usize) -> Option<usize> {
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    if cursor.is_boundary(text, 0).unwrap_or(false) {
        return Some(at);
    }
    cursor
        .prev_boundary(text, 0)
        .ok()
        .flatten()
        .filter(|&boundary| boundary > 0)
}

#[cfg(test)]
mod tests;

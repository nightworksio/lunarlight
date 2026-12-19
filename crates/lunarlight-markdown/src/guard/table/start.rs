//! What a line starts with, read two ways: every marker it may start
//! with, and the markers the parser takes for certain.
//!
//! The first reading takes each marker [`opener`] finds, which is more
//! than the parser takes, and never fewer: it says where a line may open a
//! container. The second stops at the first of those the parser may not
//! take, a list marker it does not read, or a footnote's label it refuses,
//! and says what a line certainly is: what it holds after its markers, and
//! which of them it starts with.

use markdown::Constructs;

use crate::line::{Mark, opener};

/// The labels of footnotes' definitions are at most this many bytes, as
/// the parser has them.
const LABEL: usize = 999;

/// What one line starts with.
pub(super) struct Start<'t> {
    /// What follows every marker and space the line may start with.
    pub(super) rest: &'t [u8],
    /// How many markers it may start with that may open a container.
    pub(super) marks: usize,
    /// How many of those are `>`s before any other.
    pub(super) leading: usize,
    /// What follows the markers and spaces the parser takes for certain.
    pub(super) certain: &'t [u8],
    /// How many of those markers are `>`s.
    pub(super) quotes: usize,
    /// Whether one of them is a list marker or a footnote's label, each
    /// of which opens a container wherever it is taken.
    pub(super) opening: bool,
    /// How many columns of spaces and tabs the line starts with.
    pub(super) indent: usize,
    /// Whether what follows the last marker may start with a space or a
    /// tab that the marker's container leaves to it: more than the one
    /// space a `>` takes, more than the four columns a list marker takes,
    /// or any after a footnote's label.
    pub(super) spaced: bool,
}

impl<'t> Start<'t> {
    pub(super) fn of(content: &'t [u8], constructs: &Constructs) -> Self {
        let notes = constructs.gfm_footnote_definition;
        let mut start = Self {
            rest: content,
            marks: 0,
            leading: 0,
            certain: content,
            quotes: 0,
            opening: false,
            indent: width(content, 0, content.len()),
            spaced: false,
        };
        let mut sure = true;
        // The last marker, and where what follows it starts.
        let mut marker = None;
        while let Some((length, mark)) = opener(start.rest, notes) {
            // A marker of what the parser does not read is the line's text.
            let read = match mark {
                Mark::Quote => constructs.block_quote,
                Mark::Item => constructs.list_item,
                Mark::Note | Mark::Space => true,
            };
            if !read {
                break;
            }
            let at = content.len().saturating_sub(start.rest.len());
            sure &= taken(start.rest, length, mark, constructs);
            if mark != Mark::Space {
                if mark == Mark::Quote && start.leading == start.marks {
                    start.leading = start.leading.saturating_add(1);
                }
                start.marks = start.marks.saturating_add(1);
            }
            if sure {
                start.quotes = start
                    .quotes
                    .saturating_add(usize::from(mark == Mark::Quote));
                start.opening |= matches!(mark, Mark::Item | Mark::Note);
            }
            start.rest = start.rest.get(length..).unwrap_or_default();
            if sure {
                start.certain = start.rest;
            }
            if mark != Mark::Space {
                marker = Some((mark, at.saturating_add(length)));
            }
        }
        let end = content.len().saturating_sub(start.rest.len());
        start.spaced = marker.is_some_and(|(mark, after)| {
            let run = content.get(after..end).unwrap_or_default();
            match mark {
                Mark::Quote => !matches!(run, b"" | b" "),
                Mark::Item => width(content, after, end) > 4,
                Mark::Note | Mark::Space => !run.is_empty(),
            }
        });
        start
    }
}

/// Whether the parser takes the marker of `length` bytes at the start of
/// `rest` as one, wherever a container may open: a `>` and a list marker
/// where it reads them, the latter before a space, a tab or the line's
/// end alone, and a footnote's label it reads.
pub(super) fn taken(rest: &[u8], length: usize, mark: Mark, constructs: &Constructs) -> bool {
    match mark {
        Mark::Space => true,
        Mark::Quote => constructs.block_quote,
        Mark::Item => constructs.list_item && matches!(rest.get(length), None | Some(b' ' | b'\t')),
        // `[^`, the label, and `]:`.
        Mark::Note => rest.get(2..length.saturating_sub(2)).is_some_and(label),
    }
}

/// Whether the parser reads `label` as a footnote's: one byte or more, at
/// most [`LABEL`], and no space, tab or `[` but one a backslash keeps.
fn label(label: &[u8]) -> bool {
    let mut at = 0_usize;
    while let Some(&byte) = label.get(at) {
        match byte {
            b' ' | b'\t' | b'[' => return false,
            b'\\' if matches!(label.get(at.saturating_add(1)), Some(b'[' | b'\\' | b']')) => {
                at = at.saturating_add(2);
            }
            _ => at = at.saturating_add(1),
        }
    }
    (1..=LABEL).contains(&label.len())
}

/// How many columns the spaces and tabs of `content` from `from` take at
/// least, up to `to` or the first byte that is neither, a tab reaching the
/// next multiple of four. A tab at `from`, past the line's start, may be
/// partly taken by the marker before it, so it counts as one column there.
pub(super) fn width(content: &[u8], from: usize, to: usize) -> usize {
    let mut column = 0_usize;
    let mut start = None;
    for (at, byte) in content.iter().enumerate().take(to) {
        if at == from {
            start = Some(column);
        }
        match byte {
            b' ' => column = column.saturating_add(1),
            b'\t' => {
                let next = column.saturating_add(4).saturating_sub(column % 4);
                if at == from && from > 0 {
                    start = Some(next.saturating_sub(1));
                }
                column = next;
            }
            _ if at < from => column = column.saturating_add(1),
            _ => break,
        }
    }
    start.map_or(0, |start| column.saturating_sub(start))
}

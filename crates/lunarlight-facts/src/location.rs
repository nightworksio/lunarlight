//! Where something is in a source.

use std::ops::Range;

/// How many bytes one step of [`Lines::characters`] covers.
const STEP: usize = 64;

/// Where a piece of a source is: its exact bytes, and the line and the
/// column a person finds it at.
///
/// The bytes are the answer an editor of the source needs. Whatever lies
/// between two locations, such as a comment or a comma, can be copied as it
/// stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Location {
    /// The first byte.
    pub start: usize,
    /// The byte after the last one.
    pub end: usize,
    /// The line of the first byte, from 1.
    pub line: usize,
    /// The column of the first byte, from 1, in characters. An editor that
    /// counts another unit works it out from [`start`](Self::start).
    pub column: usize,
}

impl Location {
    /// The bytes, as a range to slice the source with.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    /// The text at this location of `source`, or `None` where `source` is
    /// not the one the location came from and has no such text.
    #[must_use]
    pub fn text<'source>(&self, source: &'source str) -> Option<&'source str> {
        source.get(self.range())
    }
}

/// The lines of a source, which turn its bytes into [`Location`]s.
///
/// A fact already has its location. This is for a caller that reads the
/// syntax tree itself, whose nodes know their bytes and not their lines.
pub struct Lines<'source> {
    source: &'source [u8],
    /// The first byte of each line.
    starts: Vec<usize>,
    /// How many characters start before each [`STEP`] of bytes. Without it a
    /// column is counted from the start of its line, and a source that is
    /// one long line takes the square of its length.
    characters: Vec<usize>,
}

impl<'source> Lines<'source> {
    /// The lines of `source`.
    #[must_use]
    pub fn new(source: &'source str) -> Self {
        let source = source.as_bytes();
        let breaks = source
            .iter()
            .enumerate()
            .filter(|(_, byte)| **byte == b'\n');
        let starts = std::iter::once(0).chain(breaks.map(|(at, _)| at + 1));
        let mut before = 0;
        let mut characters = vec![before];
        for chunk in source.chunks(STEP) {
            before += begun(chunk);
            characters.push(before);
        }
        Self {
            source,
            starts: starts.collect(),
            characters,
        }
    }

    /// The location of `bytes`. A range beyond the source is taken as far as
    /// the source goes.
    #[must_use]
    pub fn locate(&self, bytes: Range<usize>) -> Location {
        let end = bytes.end.min(self.source.len());
        let start = bytes.start.min(end);
        let line = self.starts.partition_point(|first| *first <= start);
        let first = line.checked_sub(1).and_then(|line| self.starts.get(line));
        let before = first.map_or(0, |first| self.count(*first));
        Location {
            start,
            end,
            line,
            column: self.count(start) - before + 1,
        }
    }

    /// How many characters start before the byte at `offset`.
    fn count(&self, offset: usize) -> usize {
        let step = offset / STEP;
        let before = self.characters.get(step).copied().unwrap_or_default();
        let rest = self.source.get(step * STEP..offset).unwrap_or_default();
        before + begun(rest)
    }
}

/// How many characters start in `bytes`: every byte of UTF-8 but the ones
/// that continue a character.
fn begun(bytes: &[u8]) -> usize {
    bytes.iter().filter(|byte| **byte & 0xC0 != 0x80).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line and the column of `needle` in `source`.
    fn place(source: &str, needle: &str) -> (usize, usize) {
        let start = source.find(needle).unwrap();
        let found = Lines::new(source).locate(start..start + needle.len());
        assert_eq!(found.text(source), Some(needle));
        assert_eq!(found.range(), start..start + needle.len());
        (found.line, found.column)
    }

    #[test]
    fn lines_and_columns_start_at_one() {
        assert_eq!(place("ab\ncd\n\nef", "a"), (1, 1));
        assert_eq!(place("ab\ncd\n\nef", "b"), (1, 2));
        assert_eq!(place("ab\ncd\n\nef", "\nc"), (1, 3));
        assert_eq!(place("ab\ncd\n\nef", "cd"), (2, 1));
        assert_eq!(place("ab\ncd\n\nef", "f"), (4, 2));
        assert_eq!(place("ab\r\ncd", "d"), (2, 2));
    }

    #[test]
    fn a_column_counts_characters_and_not_bytes() {
        assert_eq!(place("é\u{1f469}x", "x"), (1, 3));
        assert_eq!(place("éé\né\u{1f469}x", "x"), (2, 3));
    }

    #[test]
    fn a_column_is_right_wherever_it_falls_among_the_steps() {
        // Two bytes to a character and seven characters to a line, so lines
        // and characters both fall across the steps.
        let line = "éàüïöç\n";
        let source = line.repeat(40);
        let lines = Lines::new(&source);
        for (nth, (start, character)) in source.char_indices().enumerate() {
            let found = lines.locate(start..start + character.len_utf8());
            assert_eq!((found.line, found.column), (nth / 7 + 1, nth % 7 + 1));
        }
    }

    #[test]
    fn the_end_of_a_source_has_a_location_at_any_length() {
        for length in [0, 1, 63, 64, 65, 128] {
            let source = "x".repeat(length);
            let end = Lines::new(&source).locate(length..length);
            assert_eq!((end.line, end.column), (1, length + 1));
            assert_eq!(end.range(), length..length);
        }
    }

    #[test]
    fn a_range_beyond_the_source_is_cut_to_it() {
        let lines = Lines::new("ab\ncd");
        assert_eq!(lines.locate(4..90), lines.locate(4..5));
        assert_eq!(lines.locate(80..90), lines.locate(5..5));
        assert_eq!(lines.locate(80..90).line, 2);
        assert_eq!(lines.locate(4..90).text("ab"), None);
    }
}

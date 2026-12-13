//! Where something is in a source.

use std::ops::Range;

use lunarlight_lines::{Ends, Position, Unit};

/// Where a piece of a source is: its exact bytes, and the line and the
/// column a person finds it at.
///
/// The bytes are the answer an editor of the source needs. Whatever lies
/// between two locations, such as a comment or a comma, can be copied as it
/// stands. The line and the column are a [`Position`], the shape every
/// component names a place in a text with, so a fact turns into a doctor
/// finding with `(file, location.position).into()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Location {
    /// The first byte.
    pub start: usize,
    /// The byte after the last one.
    pub end: usize,
    /// The line and the column of the first byte, both from 1. The column
    /// counts characters, as a person and a compiler's message do; an editor
    /// that counts another [`Unit`] works it out from
    /// [`start`](Self::start) with `lunarlight_lines::Lines`.
    pub position: Position,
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
///
/// A line ends at `\n`, and `\r\n` is one line end. A lone `\r` is part of
/// its line, as compilers count it, so a fact is on the line a compiler's
/// message about the same code names.
pub struct Lines<'source> {
    lines: lunarlight_lines::Lines<'source>,
}

impl<'source> Lines<'source> {
    /// The lines of `source`.
    #[must_use]
    pub fn new(source: &'source str) -> Self {
        Self {
            lines: lunarlight_lines::Lines::with_ends(source, Ends::Newline),
        }
    }

    /// The location of `bytes`. A range beyond the source is taken as far as
    /// the source goes.
    ///
    /// A start inside a character has the column of the character after it:
    /// the characters counted are the ones that start before it.
    #[must_use]
    pub fn locate(&self, bytes: Range<usize>) -> Location {
        let source = self.lines.text();
        let end = bytes.end.min(source.len());
        let start = bytes.start.min(end);
        let counted = source.ceil_char_boundary(start);
        let column = self.lines.position(counted, Unit::Char);
        Location {
            start,
            end,
            position: Position::new(self.lines.line_of(start), column.map_or(1, |at| at.column)),
        }
    }
}

/// Where `text` is next in `source`, from `at`: the step each template
/// reader takes to the end of what it is reading.
#[cfg(any(feature = "blade", feature = "script"))]
pub(crate) fn next(source: &str, at: usize, text: &str) -> Option<usize> {
    Some(at.saturating_add(source.get(at..)?.find(text)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line and the column of `needle` in `source`.
    fn place(source: &str, needle: &str) -> (usize, usize) {
        let start = source.find(needle).unwrap();
        let found = Lines::new(source).locate(start..start.saturating_add(needle.len()));
        assert_eq!(found.text(source), Some(needle));
        assert_eq!(found.range(), start..start.saturating_add(needle.len()));
        (found.position.line, found.position.column)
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
            assert_eq!(
                (found.position.line, found.position.column),
                (nth / 7 + 1, nth % 7 + 1)
            );
        }
    }

    #[test]
    fn the_end_of_a_source_has_a_location_at_any_length() {
        for length in [0, 1, 63, 64, 65, 128] {
            let source = "x".repeat(length);
            let end = Lines::new(&source).locate(length..length);
            assert_eq!((end.position.line, end.position.column), (1, length + 1));
            assert_eq!(end.range(), length..length);
        }
    }

    #[test]
    fn a_lone_carriage_return_is_part_of_its_line() {
        assert_eq!(place("a\rb\nc", "b"), (1, 3));
        assert_eq!(place("a\rb\nc", "c"), (2, 1));
    }

    #[test]
    fn a_start_inside_a_character_counts_that_character_before_it() {
        let lines = Lines::new("a\né\u{1f469}x");
        let inside = |start: usize| {
            let found = lines.locate(start..start);
            (found.start, found.position.line, found.position.column)
        };
        assert_eq!(inside(3), (3, 2, 2));
        assert_eq!(inside(4), (4, 2, 2));
        assert_eq!(inside(5), (5, 2, 3));
        assert_eq!(inside(7), (7, 2, 3));
        assert_eq!(inside(8), (8, 2, 3));
    }

    #[test]
    fn a_range_beyond_the_source_is_cut_to_it() {
        let lines = Lines::new("ab\ncd");
        assert_eq!(lines.locate(4..90), lines.locate(4..5));
        assert_eq!(lines.locate(80..90), lines.locate(5..5));
        assert_eq!(lines.locate(80..90).position.line, 2);
        assert_eq!(lines.locate(4..90).text("ab"), None);
    }
}

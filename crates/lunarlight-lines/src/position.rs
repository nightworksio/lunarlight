//! A line and a column, and what a column counts.

use std::fmt;

/// A place in a text as a person or an editor names it: a line and a
/// column in it, both from 1.
///
/// What the column counts is the [`Unit`] it was asked in, which a
/// position does not carry: it is the caller's to keep, as it is the
/// editor's to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Position {
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1: the first byte, character or code unit of the
    /// line is column 1.
    pub column: usize,
}

impl Position {
    /// The column `column` of the line `line`, both from 1.
    #[must_use]
    pub const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// `line:column`, as a compiler writes one and an editor opens one.
impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// What a column counts.
///
/// One text has three columns at the same place when its line holds more
/// than ASCII, and each reader of a position counts one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    /// Bytes of UTF-8: what a parser's offsets count, and the one unit in
    /// which every byte has a column, a byte inside a character included.
    Byte,
    /// Characters, Unicode scalar values: what a person counts, and what a
    /// compiler's or a terminal's `file:line:column` names.
    Char,
    /// UTF-16 code units: what the Language Server Protocol counts by
    /// default, and JavaScript's strings. A character beyond `U+FFFF` is two
    /// of them, and no column falls between the two.
    Utf16,
}

impl Unit {
    /// Whether a column in this unit names the byte `at` of `text`: every
    /// byte in bytes, and only the start of a character in the others.
    pub(crate) fn names(self, text: &str, at: usize) -> bool {
        self == Self::Byte || text.is_char_boundary(at)
    }

    /// How many of this unit `byte` begins. Every character is counted at
    /// its first byte, so a byte that continues a character begins none.
    pub(crate) fn weight(self, byte: u8) -> usize {
        let begins = usize::from(byte & 0xC0 != 0x80);
        match self {
            Self::Byte => 1,
            Self::Char => begins,
            // Only a character of four bytes begins with `0xF0` or above,
            // and only those are beyond `U+FFFF`.
            Self::Utf16 => begins.saturating_add(usize::from(byte >= 0xF0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_is_written_as_line_colon_column() {
        assert_eq!(Position::new(3, 7).to_string(), "3:7");
        assert_eq!(Position::new(3, 7), Position { line: 3, column: 7 });
    }

    #[test]
    fn positions_sort_by_line_then_column() {
        assert!(Position::new(1, 9) < Position::new(2, 1));
        assert!(Position::new(2, 1) < Position::new(2, 2));
    }

    #[test]
    fn each_unit_counts_a_character_at_its_first_byte() {
        for (character, char, utf16) in [("a", 1, 1), ("é", 1, 1), ("€", 1, 1), ("👩", 1, 2)] {
            let bytes = character.as_bytes();
            let count = |unit: Unit| bytes.iter().map(|byte| unit.weight(*byte)).sum::<usize>();
            assert_eq!(count(Unit::Byte), bytes.len(), "{character}");
            assert_eq!(count(Unit::Char), char, "{character}");
            assert_eq!(count(Unit::Utf16), utf16, "{character}");
            assert_eq!(count(Unit::Utf16), character.encode_utf16().count());
            let rest = bytes.iter().skip(1);
            assert!(rest.clone().all(|byte| Unit::Char.weight(*byte) == 0));
            assert!(rest.clone().all(|byte| Unit::Utf16.weight(*byte) == 0));
        }
    }
}

//! Why an offset or a position has no answer, or a range no text.

use lunarlight_said::Sentence;

use crate::messages;

/// Why an offset has no position, a position no offset, or a range of a
/// text names no part of it.
///
/// Each holds numbers and nothing of the text, so any of them may be
/// printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The offset is past the end of the text, which is `length` bytes
    /// long. The end itself, where a cursor after the last character is,
    /// has a position.
    PastEnd {
        /// The offset asked about.
        offset: usize,
        /// How long the text is, in bytes.
        length: usize,
    },
    /// The offset, or the column, falls inside a character, which a column
    /// in characters or in UTF-16 cannot name: a byte that continues a
    /// character, or the second half of a UTF-16 surrogate pair.
    InsideCharacter {
        /// Where the character starts, in bytes.
        start: usize,
    },
    /// The text has no line of that number. Lines count from 1 to `lines`.
    NoLine {
        /// The line asked for.
        line: usize,
        /// How many lines the text has.
        lines: usize,
    },
    /// The line has no column of that number: columns count from 1, and
    /// end where the line does, after its line end.
    NoColumn {
        /// The line asked about.
        line: usize,
        /// The column asked for.
        column: usize,
    },
    /// A range comes before what it follows: it ends, at `start`, before it
    /// starts, at `after`, or it starts, at `start`, before the range
    /// before it does, at `after`.
    OutOfOrder {
        /// The byte that comes too early.
        start: usize,
        /// The byte it follows.
        after: usize,
    },
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::PastEnd { .. } => "past_end",
            Self::InsideCharacter { .. } => "inside_character",
            Self::NoLine { .. } => "no_line",
            Self::NoColumn { .. } => "no_column",
            Self::OutOfOrder { .. } => "out_of_order",
        }
    }
}

impl Error {
    /// What it says, with its id and its numbers, for whoever puts it into
    /// another language.
    #[must_use]
    pub fn message(&self) -> Sentence<'static> {
        match *self {
            Self::PastEnd { offset, length } => messages::place_past_end(offset, length),
            Self::InsideCharacter { start } => messages::place_inside_character(start),
            Self::NoLine { line, lines } => messages::place_no_line(line, lines),
            Self::NoColumn { line, column } => messages::place_no_column(line, column),
            Self::OutOfOrder { start, after } => messages::place_out_of_order(start, after),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_name_and_a_message_without_the_text() {
        let errors = [
            (
                Error::PastEnd {
                    offset: 9,
                    length: 4,
                },
                "past_end",
                "byte 9 is past the end of a text of 4 bytes",
            ),
            (
                Error::PastEnd {
                    offset: 2,
                    length: 1,
                },
                "past_end",
                "byte 2 is past the end of a text of 1 byte",
            ),
            (
                Error::InsideCharacter { start: 2 },
                "inside_character",
                "the place is inside the character at byte 2",
            ),
            (
                Error::NoLine { line: 5, lines: 3 },
                "no_line",
                "the text has no line 5, only 3",
            ),
            (
                Error::NoColumn { line: 2, column: 0 },
                "no_column",
                "line 2 has no column 0",
            ),
            (
                Error::OutOfOrder { start: 1, after: 4 },
                "out_of_order",
                "byte 1 comes before byte 4, which it follows",
            ),
        ];
        for (error, name, message) in errors {
            assert_eq!(error.kind(), name);
            assert_eq!(error.to_string(), message);
        }
    }
}

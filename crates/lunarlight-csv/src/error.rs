//! Why a file is not read.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Message;

use crate::messages;

/// What is wrong with a file.
///
/// None holds a part of the file, as no [`Reason`] does: a cell may be
/// anything its author wrote, a credential included, and an error is the
/// thing most often printed. [`Refusal::at`] and [`Refusal::line`] say
/// where to look instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The file has more bytes than are read, counted before they are
    /// decoded.
    TooLarge {
        /// The most bytes read.
        most: usize,
    },
    /// A byte is not text in an encoding that is read: UTF-8, UTF-16 after
    /// its byte order mark, or Windows-1252 where the caller reads it. Half
    /// of a UTF-16 surrogate pair is refused too, never replaced.
    NotText,
    /// A quoted cell has no closing quote before the file ends.
    Unclosed,
    /// The file has more rows than are read.
    TooManyRows {
        /// The most rows read.
        most: usize,
    },
    /// A row is longer than is read.
    RowTooLong {
        /// The most bytes of a row read.
        most: usize,
    },
    /// A row has more cells than are read.
    TooManyCells {
        /// The most cells of a row read.
        most: usize,
    },
    /// The file has more cells than are read, all its rows together.
    TooManyFileCells {
        /// The most cells of the file read.
        most: usize,
    },
    /// A cell is longer than is read.
    CellTooLong {
        /// The most bytes of a cell read.
        most: usize,
    },
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::NotText => "not_text",
            Self::Unclosed => "unclosed",
            Self::TooManyRows { .. } => "too_many_rows",
            Self::RowTooLong { .. } => "row_too_long",
            Self::TooManyCells { .. } => "too_many_cells",
            Self::TooManyFileCells { .. } => "too_many_file_cells",
            Self::CellTooLong { .. } => "cell_too_long",
        }
    }
}

impl Kind {
    /// What is wrong, without where or how much: `a row is longer than is
    /// read`, as the twins' tables hold it.
    pub(crate) fn what(self) -> Message<'static> {
        match self {
            Self::TooLarge { .. } => lunarlight_said::refused::file_too_large().into(),
            Self::NotText => messages::kind_not_text(),
            Self::Unclosed => messages::kind_unclosed(),
            Self::TooManyRows { .. } => messages::kind_too_many_rows(),
            Self::RowTooLong { .. } => messages::kind_row_too_long(),
            Self::TooManyCells { .. } => messages::kind_too_many_cells(),
            Self::TooManyFileCells { .. } => messages::kind_too_many_file_cells(),
            Self::CellTooLong { .. } => messages::kind_cell_too_long(),
        }
    }

    /// What is wrong, and the limit the file passed for a kind that is
    /// one: `a row is longer than is read, which is 4096 bytes`.
    fn message(self) -> Message<'static> {
        let what = self.what();
        match self {
            Self::NotText | Self::Unclosed => what,
            Self::TooManyRows { most } => messages::part_rows(&what, most).into_owned(),
            Self::TooManyCells { most } | Self::TooManyFileCells { most } => {
                messages::part_cells(&what, most).into_owned()
            }
            Self::TooLarge { most } | Self::RowTooLong { most } | Self::CellTooLong { most } => {
                messages::part_bytes(&what, most).into_owned()
            }
        }
    }
}

lunarlight_said::says!(Kind);

/// A row ends at `\n`, with the `\r` before it outside quotes, so a line
/// of a refusal is counted at `\n` alone: a lone `\r` is a character of
/// its cell.
impl Reason for Kind {
    const ENDS: Ends = Ends::Newline;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

/// Why a file was refused, and where: `line 3: a row is longer than is
/// read, which is 4096 bytes`.
///
/// [`at`](Refusal::at) is a byte of the file, its byte order mark counted:
/// the byte that is not text, where a row is refused the byte the row
/// starts at, and for a file of more bytes than are read the limit. The
/// line is the one that byte is on, counted at `\n`: for a row, the line
/// it starts on. The bytes of a file are counted as they were sent, so a
/// row of UTF-16 starts at the byte of UTF-16 it was read from, and the
/// line of a file refused for its size is counted in its bytes before the
/// limit, a `\n` byte a line end.
pub type Error = Refusal<Kind>;

#[cfg(test)]
mod tests {
    use lunarlight_lines::Place;
    use lunarlight_said::Says;

    use super::*;

    #[test]
    fn each_refusal_says_what_where_and_how_much_without_the_file() {
        let cases = [
            (
                Kind::TooLarge { most: 1 },
                "too_large",
                "the file is larger than is read, which is 1 byte",
            ),
            (
                Kind::TooLarge { most: 2 },
                "too_large",
                "the file is larger than is read, which is 2 bytes",
            ),
            (
                Kind::NotText,
                "not_text",
                "a byte is not text in an encoding that is read",
            ),
            (
                Kind::Unclosed,
                "unclosed",
                "a quoted cell has no closing quote",
            ),
            (
                Kind::TooManyRows { most: 2 },
                "too_many_rows",
                "the file has more rows than are read, which is 2 rows",
            ),
            (
                Kind::TooManyRows { most: 1 },
                "too_many_rows",
                "the file has more rows than are read, which is 1 row",
            ),
            (
                Kind::RowTooLong { most: 4 },
                "row_too_long",
                "a row is longer than is read, which is 4 bytes",
            ),
            (
                Kind::TooManyCells { most: 3 },
                "too_many_cells",
                "a row has more cells than are read, which is 3 cells",
            ),
            (
                Kind::TooManyCells { most: 1 },
                "too_many_cells",
                "a row has more cells than are read, which is 1 cell",
            ),
            (
                Kind::TooManyFileCells { most: 7 },
                "too_many_file_cells",
                "the file has more cells than are read, which is 7 cells",
            ),
            (
                Kind::CellTooLong { most: 5 },
                "cell_too_long",
                "a cell is longer than is read, which is 5 bytes",
            ),
        ];
        for (kind, name, message) in cases {
            let error = Error::on(kind, Place::at(9, 3));
            assert_eq!(error.kind(), name);
            assert_eq!(Reason::name(kind), name);
            assert_eq!(kind.to_string(), message);
            assert_eq!(error.to_string(), format!("line 3: {message}"));
            assert_eq!((error.at(), error.line()), (9, 3));
            // A file larger than is read is said as every reader says it.
            let id = match kind {
                Kind::TooLarge { .. } => "said.refused.file_too_large".to_owned(),
                _ => format!("csv.kind.{name}"),
            };
            assert_eq!(kind.what().said().id(), id);
            assert!(message.starts_with(&kind.what().to_string()));
            let boxed: Box<dyn std::error::Error> = Box::new(error);
            assert_eq!(boxed.to_string(), format!("line 3: {message}"));
        }
        assert_eq!(
            Error::on(Kind::TooManyCells { most: 3 }, Place::at(5, 4))
                .said()
                .json(),
            r#"{"id":"lines.on_line","arguments":{"line":4,"fault":{"id":"csv.part.cells","arguments":{"what":{"id":"csv.kind.too_many_cells","arguments":{}},"most":3}}}}"#
        );
        assert_eq!(
            format!("{:?}", Error::on(Kind::NotText, Place::at(0, 1))),
            "Error { kind: NotText, at: 0, line: 1 }"
        );
    }

    #[test]
    fn a_line_is_counted_at_a_line_feed_alone() {
        // A lone `\r` is a character of its cell, and `\r\n` one line end.
        assert_eq!(Error::new(Kind::Unclosed, "a\rb\r\nc", 6).line(), 2);
        assert_eq!(Error::new(Kind::Unclosed, "a\rb", 2).line(), 1);
    }
}

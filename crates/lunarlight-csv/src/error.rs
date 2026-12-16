//! Why a file is not read.

use std::fmt;

use lunarlight_lines::DecodeError;

/// What is wrong with a file.
///
/// None holds a part of the file: a cell may be anything its author wrote,
/// a credential included, and an error is the thing most often printed.
/// [`Error::line`] says where to look instead.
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

    /// The limit the file passed, for a kind that is one.
    const fn most(self) -> Option<usize> {
        match self {
            Self::TooLarge { most }
            | Self::TooManyRows { most }
            | Self::RowTooLong { most }
            | Self::TooManyCells { most }
            | Self::TooManyFileCells { most }
            | Self::CellTooLong { most } => Some(most),
            Self::NotText | Self::Unclosed => None,
        }
    }

    /// What the limit counts, as one and as many, so that a message says
    /// `1 row` and `2 rows`.
    const fn units(self) -> [&'static str; 2] {
        match self {
            Self::TooManyRows { .. } => ["row", "rows"],
            Self::TooManyCells { .. } | Self::TooManyFileCells { .. } => ["cell", "cells"],
            _ => ["byte", "bytes"],
        }
    }
}

/// What is wrong, without where or how much: `a row is longer than is
/// read`.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge { .. } => "the file is larger than is read",
            Self::NotText => "a byte is not text in an encoding that is read",
            Self::Unclosed => "a quoted cell has no closing quote",
            Self::TooManyRows { .. } => "the file has more rows than are read",
            Self::RowTooLong { .. } => "a row is longer than is read",
            Self::TooManyCells { .. } => "a row has more cells than are read",
            Self::TooManyFileCells { .. } => "the file has more cells than are read",
            Self::CellTooLong { .. } => "a cell is longer than is read",
        })
    }
}

/// Why a file was refused, and where.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    line: Option<usize>,
    at: Option<usize>,
}

impl Error {
    /// The error of `kind`, about the whole file. The reader makes its own;
    /// a caller makes one to hold a refusal it was told of, or to test
    /// what it does with one.
    #[must_use]
    pub const fn whole(kind: Kind) -> Self {
        Self {
            kind,
            line: None,
            at: None,
        }
    }

    /// The error of `kind`, in the row that starts on `line`, made as
    /// [`whole`](Self::whole) is.
    #[must_use]
    pub const fn on(kind: Kind, line: usize) -> Self {
        Self {
            kind,
            line: Some(line),
            at: None,
        }
    }

    /// The file is not text, or more of it than is read, as the decoding
    /// says.
    pub(crate) fn decoded(error: DecodeError, most: usize) -> Self {
        match error.place() {
            Some(place) => Self {
                kind: Kind::NotText,
                line: Some(place.line()),
                at: Some(place.offset()),
            },
            None => Self::whole(Kind::TooLarge { most }),
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What is wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The line it is on, counted from one at `\n`: the line a row that
    /// passes a limit or never closes its quote starts on, or the line of a
    /// byte that is not text. `None` for what is about the whole file.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        self.line
    }

    /// The byte of the file that is not text, its byte order mark counted.
    /// `None` for every other kind.
    #[must_use]
    pub const fn at(&self) -> Option<usize> {
        self.at
    }
}

/// `line 3: a row is longer than is read, which is 4096 bytes`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(f, "line {line}: ")?;
        }
        write!(f, "{}", self.kind)?;
        if let Some(at) = self.at {
            write!(f, ", at byte {at}")?;
        }
        match (self.kind.most(), self.kind.units()) {
            (Some(1), [one, _]) => write!(f, ", which is 1 {one}"),
            (Some(most), [_, many]) => write!(f, ", which is {most} {many}"),
            (None, _) => Ok(()),
        }
    }
}

/// The kind, the line and the byte, each a field of its own, as a log reads
/// them.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("line", &self.line)
            .field("at", &self.at)
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use lunarlight_lines::Decoding;

    use super::*;

    #[test]
    fn each_refusal_says_what_where_and_how_much_without_the_file() {
        let not_text = Decoding::new(64).decode(b"a\n\xFF").unwrap_err();
        let too_large = Decoding::new(1).decode(b"ab").unwrap_err();
        let cases = [
            (
                Error::decoded(too_large, 1),
                "too_large",
                "the file is larger than is read, which is 1 byte",
            ),
            (
                Error::whole(Kind::TooLarge { most: 2 }),
                "too_large",
                "the file is larger than is read, which is 2 bytes",
            ),
            (
                Error::decoded(not_text, 64),
                "not_text",
                "line 2: a byte is not text in an encoding that is read, at byte 2",
            ),
            (
                Error::on(Kind::Unclosed, 3),
                "unclosed",
                "line 3: a quoted cell has no closing quote",
            ),
            (
                Error::whole(Kind::TooManyRows { most: 2 }),
                "too_many_rows",
                "the file has more rows than are read, which is 2 rows",
            ),
            (
                Error::whole(Kind::TooManyRows { most: 1 }),
                "too_many_rows",
                "the file has more rows than are read, which is 1 row",
            ),
            (
                Error::on(Kind::RowTooLong { most: 4 }, 2),
                "row_too_long",
                "line 2: a row is longer than is read, which is 4 bytes",
            ),
            (
                Error::on(Kind::TooManyCells { most: 3 }, 4),
                "too_many_cells",
                "line 4: a row has more cells than are read, which is 3 cells",
            ),
            (
                Error::on(Kind::TooManyCells { most: 1 }, 4),
                "too_many_cells",
                "line 4: a row has more cells than are read, which is 1 cell",
            ),
            (
                Error::whole(Kind::TooManyFileCells { most: 7 }),
                "too_many_file_cells",
                "the file has more cells than are read, which is 7 cells",
            ),
            (
                Error::on(Kind::CellTooLong { most: 5 }, 1),
                "cell_too_long",
                "line 1: a cell is longer than is read, which is 5 bytes",
            ),
        ];
        for (error, kind, message) in cases {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.reason().name(), kind);
            assert_eq!(error.to_string(), message);
            let boxed: Box<dyn std::error::Error> = Box::new(error);
            assert_eq!(boxed.to_string(), message);
        }
        let placed = Error::decoded(Decoding::new(64).decode(b"\xFF").unwrap_err(), 64);
        assert_eq!((placed.line(), placed.at()), (Some(1), Some(0)));
        assert_eq!(
            format!("{placed:?}"),
            "Error { kind: NotText, line: Some(1), at: Some(0) }"
        );
        assert_eq!(
            (
                Error::whole(Kind::NotText).line(),
                Error::whole(Kind::NotText).at()
            ),
            (None, None)
        );
    }
}

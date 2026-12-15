//! Why a file is not read, or a path's owners not looked for.

use std::fmt;

/// Why a whole file is refused, or why a path's owners are not looked for.
///
/// A line that cannot be read is no error: it is [`Skipped`](crate::Skipped),
/// and the rest of the file is read, as each forge reads it. Each of these
/// holds numbers at most, and nothing of the file or the path, so any of
/// them may be printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The file is longer than [`Limits::bytes`](crate::Limits::bytes)
    /// allows. GitHub reads no file of more than 3 MiB.
    TooLong {
        /// How long the file is, in bytes.
        bytes: usize,
        /// The most bytes that are read.
        most: usize,
    },
    /// The file has more lines than [`Limits::lines`](crate::Limits::lines)
    /// allows.
    TooManyLines {
        /// How many lines the file has.
        lines: usize,
        /// The most lines that are read.
        most: usize,
    },
    /// A Forgejo file's expressions compile to more than
    /// [`Limits::compiled`](crate::Limits::compiled) together.
    Compiled {
        /// The most bytes they may compile to.
        most: usize,
    },
    /// The path is longer than
    /// [`Limits::path_bytes`](crate::Limits::path_bytes) allows.
    PathTooLong {
        /// How long the path is, in bytes.
        bytes: usize,
        /// The most bytes of a path that are read.
        most: usize,
    },
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::TooManyLines { .. } => "too_many_lines",
            Self::Compiled { .. } => "compiled",
            Self::PathTooLong { .. } => "path_too_long",
        }
    }
}

/// Each count with the words that agree with it: `1 byte`, `2 bytes`, and
/// `at most 1 is read`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let are = |most: usize| if most == 1 { "is" } else { "are" };
        let unit = |count: usize| if count == 1 { "byte" } else { "bytes" };
        match *self {
            Self::TooLong { bytes, most } => write!(
                f,
                "the file is {bytes} {} long, and at most {most} {} read",
                unit(bytes),
                are(most)
            ),
            Self::TooManyLines { lines, most } => write!(
                f,
                "the file has {lines} {}, and at most {most} {} read",
                if lines == 1 { "line" } else { "lines" },
                are(most)
            ),
            Self::Compiled { most } => write!(
                f,
                "the file's expressions compile to more than {most} {} together",
                unit(most)
            ),
            Self::PathTooLong { bytes, most } => write!(
                f,
                "the path is {bytes} {} long, and at most {most} {} read",
                unit(bytes),
                are(most)
            ),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;

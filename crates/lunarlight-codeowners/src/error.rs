//! Why a file is not read, or a path's owners not looked for.

use lunarlight_said::Message;

use crate::messages;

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

    /// The limit that was passed: of the file's bytes or lines, of what its
    /// expressions compile to, or of a path's bytes. Every refusal passes
    /// one, so a binding reads it without matching on a kind it cannot
    /// know of.
    #[must_use]
    pub const fn most(self) -> usize {
        match self {
            Self::TooLong { most, .. }
            | Self::TooManyLines { most, .. }
            | Self::Compiled { most }
            | Self::PathTooLong { most, .. } => most,
        }
    }
}

impl Error {
    /// Each count with the words that agree with it: `1 byte`, `2 bytes`,
    /// and `at most 1 is read`.
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLong { bytes, most } => messages::too_long(bytes, most),
            Self::TooManyLines { lines, most } => messages::too_many_lines(lines, most),
            Self::Compiled { most } => messages::compiled(most),
            Self::PathTooLong { bytes, most } => messages::path_too_long(bytes, most),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;

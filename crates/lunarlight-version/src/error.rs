//! Why a text is not a version of the scheme it was read in.

use std::fmt;

/// Why a text is not a version of the scheme it was read in.
///
/// Each holds numbers and nothing of the text, so any of them may be
/// printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The text is empty, or only space.
    Empty,
    /// The text is longer than `limit` bytes.
    TooLong {
        /// The most bytes a version may have.
        limit: usize,
    },
    /// The text is not written as the scheme writes a version, from byte
    /// `at` on.
    Syntax {
        /// Where the text stops being a version, in bytes from its start.
        at: usize,
    },
    /// A number at byte `at` starts with a zero, which `SemVer` does not
    /// allow, so that one version has one spelling.
    LeadingZero {
        /// Where the number starts, in bytes.
        at: usize,
    },
    /// A number at byte `at` is larger than the scheme's own readers hold.
    TooLarge {
        /// Where the number starts, in bytes.
        at: usize,
    },
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong { .. } => "too_long",
            Self::Syntax { .. } => "syntax",
            Self::LeadingZero { .. } => "leading_zero",
            Self::TooLarge { .. } => "too_large",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the version is empty"),
            Self::TooLong { limit: 1 } => f.write_str("the version is longer than 1 byte"),
            Self::TooLong { limit } => write!(f, "the version is longer than {limit} bytes"),
            Self::Syntax { at } => write!(f, "the text is not a version from byte {at}"),
            Self::LeadingZero { at } => write!(f, "the number at byte {at} starts with a zero"),
            Self::TooLarge { at } => write!(f, "the number at byte {at} is too large"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_kind_and_a_message_without_the_text() {
        let errors = [
            (Error::Empty, "empty", "the version is empty"),
            (
                Error::TooLong { limit: 9 },
                "too_long",
                "the version is longer than 9 bytes",
            ),
            (
                Error::TooLong { limit: 1 },
                "too_long",
                "the version is longer than 1 byte",
            ),
            (
                Error::Syntax { at: 3 },
                "syntax",
                "the text is not a version from byte 3",
            ),
            (
                Error::LeadingZero { at: 2 },
                "leading_zero",
                "the number at byte 2 starts with a zero",
            ),
            (
                Error::TooLarge { at: 4 },
                "too_large",
                "the number at byte 4 is too large",
            ),
        ];
        for (error, kind, message) in errors {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.to_string(), message);
        }
    }
}

//! Why a glob or a path is refused.

use std::fmt;

/// Why a glob is refused, or why a path does not stay below its root.
///
/// Each holds a number at most and nothing of the text, so any of them may
/// be printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The glob is longer than [`MOST_BYTES`](crate::MOST_BYTES).
    TooLong {
        /// How long the glob is, in bytes.
        length: usize,
    },
    /// It starts at the root of a file system rather than below one: with
    /// `/` or `\`, or with a drive such as `C:`.
    Absolute,
    /// A segment of it is `..`, which climbs out of the directory it is in.
    Parent,
    /// It holds a `\`, which one file system reads as a separator and
    /// another as a character of a name, so where it leads depends on the
    /// machine.
    Backslash,
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::Absolute => "absolute",
            Self::Parent => "parent",
            Self::Backslash => "backslash",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { length } => write!(
                f,
                "the glob is {length} bytes long, and at most {} are read",
                crate::MOST_BYTES
            ),
            Self::Absolute => f.write_str("it starts at the root of a file system, not below it"),
            Self::Parent => f.write_str("a segment of it is `..`, which climbs out of its root"),
            Self::Backslash => f.write_str(
                "it holds a `\\`, which one file system reads as a separator and another does not",
            ),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_kind_and_says_what_is_wrong() {
        for (error, kind, said) in [
            (Error::TooLong { length: 5000 }, "too_long", "5000 bytes"),
            (Error::Absolute, "absolute", "root of a file system"),
            (Error::Parent, "parent", "`..`"),
            (Error::Backslash, "backslash", "`\\`"),
        ] {
            assert_eq!(error.kind(), kind);
            assert!(error.to_string().contains(said), "{error}");
        }
        assert!(
            Error::TooLong { length: 5000 }
                .to_string()
                .contains("at most 4096")
        );
    }
}

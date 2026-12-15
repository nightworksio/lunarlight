//! Why a glob or a path is refused, or a path cannot be written back.

use std::fmt;

/// Why a glob is refused, why a path does not stay below its root, or why
/// a glob cannot write a path back from what its wildcards took
/// ([`Glob::fill`](crate::Glob::fill)).
///
/// Each holds a number at most and nothing of the text, so any of them may
/// be printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The glob is longer than its [`Limits`](crate::Limits) take,
    /// [`MOST_BYTES`](crate::MOST_BYTES) unless the caller says otherwise.
    TooLong {
        /// How long the glob is, in bytes.
        length: usize,
        /// The most bytes that are read.
        most: usize,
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
    /// Read [`strict`](crate::Options::strict)ly, a class that its segment
    /// never closes, `[]` and `[!]` among them.
    Unclosed,
    /// Read [`strict`](crate::Options::strict)ly, a range of a class whose
    /// end is below its start, such as `[z-a]`, which holds nothing.
    Backward,
    /// Read [`strict`](crate::Options::strict)ly with slots, a slot written
    /// with a form other than `word`, such as `{to:wrod}`, which would stand
    /// for itself.
    UnknownForm {
        /// Where its `{` is in the glob, in bytes.
        at: usize,
    },
    /// A `?`, a class or a word of the glob that no capture gives a text,
    /// which it cannot write back as nothing.
    Unfilled,
    /// A text given a wildcard within a segment holds a `/`, which would
    /// make the path written another segment deeper.
    Slash,
    /// A text given a named slot is longer than a slot takes.
    SlotTooLong {
        /// How long the text is, in bytes.
        length: usize,
        /// The most bytes a slot takes.
        most: usize,
    },
    /// A text given a wildcard is not one it takes: a `?` or a class given
    /// other than one character it takes, a deep segment before more of the
    /// glob given a text that is not empty and does not end in `/`, or a
    /// word given a text that is empty or holds white space, or that the path
    /// written goes on from without white space, a `/` or its end.
    Untaken,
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
            Self::Unclosed => "unclosed",
            Self::Backward => "backward",
            Self::UnknownForm { .. } => "unknown_form",
            Self::Unfilled => "unfilled",
            Self::Slash => "slash",
            Self::SlotTooLong { .. } => "slot_too_long",
            Self::Untaken => "untaken",
        }
    }
}

/// Each count with the words that agree with it: `1 byte`, `2 bytes`, and
/// `at most 1 is read`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = |length: usize| if length == 1 { "byte" } else { "bytes" };
        match *self {
            Self::TooLong { length, most } => write!(
                f,
                "the glob is {length} {} long, and at most {most} {} read",
                unit(length),
                if most == 1 { "is" } else { "are" }
            ),
            Self::Absolute => f.write_str("it starts at the root of a file system, not below it"),
            Self::Parent => f.write_str("a segment of it is `..`, which climbs out of its root"),
            Self::Backslash => f.write_str(
                "it holds a `\\`, which one file system reads as a separator and another does not",
            ),
            Self::Unclosed => f.write_str("a class of it opens with `[` and never closes"),
            Self::Backward => f.write_str(
                "a range of a class of it ends below where it starts, and holds nothing",
            ),
            Self::UnknownForm { at } => write!(
                f,
                "a slot of it at byte {at} is written with a form other than `word`"
            ),
            Self::Unfilled => f.write_str(
                "a `?`, a class or a word of the glob has no text to be written back with",
            ),
            Self::Slash => f.write_str("a text given a wildcard within a segment holds a `/`"),
            Self::SlotTooLong { length, most } => write!(
                f,
                "a text given a slot is {length} {} long, and a slot takes at most {most}",
                unit(length)
            ),
            Self::Untaken => f.write_str("a text given a wildcard of the glob is not one it takes"),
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
            (
                Error::TooLong {
                    length: 5000,
                    most: 4096,
                },
                "too_long",
                "5000 bytes",
            ),
            (Error::Unclosed, "unclosed", "never closes"),
            (Error::Backward, "backward", "ends below"),
            (
                Error::UnknownForm { at: 4 },
                "unknown_form",
                "at byte 4 is written with a form other than `word`",
            ),
            (Error::Absolute, "absolute", "root of a file system"),
            (Error::Parent, "parent", "`..`"),
            (Error::Backslash, "backslash", "`\\`"),
            (Error::Unfilled, "unfilled", "no text"),
            (Error::Slash, "slash", "holds a `/`"),
            (
                Error::SlotTooLong {
                    length: 300,
                    most: 255,
                },
                "slot_too_long",
                "300 bytes long, and a slot takes at most 255",
            ),
            (Error::Untaken, "untaken", "not one it takes"),
        ] {
            assert_eq!(error.kind(), kind);
            assert!(error.to_string().contains(said), "{error}");
        }
        let long = Error::TooLong {
            length: 5000,
            most: 4096,
        };
        assert!(long.to_string().contains("at most 4096"));
        for (error, said) in [
            (
                Error::TooLong { length: 1, most: 0 },
                "the glob is 1 byte long, and at most 0 are read",
            ),
            (
                Error::TooLong { length: 2, most: 1 },
                "the glob is 2 bytes long, and at most 1 is read",
            ),
            (
                Error::TooLong { length: 3, most: 2 },
                "the glob is 3 bytes long, and at most 2 are read",
            ),
            (
                Error::SlotTooLong { length: 1, most: 0 },
                "a text given a slot is 1 byte long, and a slot takes at most 0",
            ),
            (
                Error::SlotTooLong { length: 2, most: 1 },
                "a text given a slot is 2 bytes long, and a slot takes at most 1",
            ),
        ] {
            assert_eq!(error.to_string(), said);
        }
    }
}

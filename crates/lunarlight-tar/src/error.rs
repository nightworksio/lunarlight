//! Why bytes are not a tar archive this reader takes.

use std::fmt;

/// What is wrong with bytes read as a tar archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The archive holds more than `most` entries.
    TooManyEntries {
        /// The most entries an archive may hold.
        most: usize,
    },
    /// An entry, or a header that says more of the entry after it, holds
    /// more than `most` bytes.
    EntryTooLarge {
        /// The most bytes one entry may hold.
        most: u64,
    },
    /// The entries hold more than `most` bytes together.
    TooLarge {
        /// The most bytes all entries may hold together.
        most: u64,
    },
    /// A path is longer than `most` bytes.
    PathTooLong {
        /// The most bytes a path may have.
        most: usize,
    },
    /// A path has more than `most` segments.
    TooDeep {
        /// The most segments a path may have.
        most: usize,
    },
    /// A path starts at the root of a file system: with `/` or `\`, or with
    /// a drive such as `C:`.
    Absolute,
    /// A segment of a path is `..`, which climbs out of the directory the
    /// archive is unpacked into.
    Parent,
    /// A path holds a `\`, which one file system reads as a separator and
    /// another as a character of a name.
    Backslash,
    /// A path holds a NUL, where a file system ends a name.
    Nul,
    /// A path names nothing: it is empty, or it names the directory itself
    /// and its entry is no directory.
    EmptyPath,
    /// A path is not UTF-8.
    NotText,
    /// A header's checksum is not the sum of its bytes.
    Checksum,
    /// A header is not written as tar writes one: a number is none, its
    /// format is not one of ustar's, GNU's or the first tar's, or a pax
    /// record is not `<length> <key>=<value>` and a line end.
    Header,
    /// The archive ends before the two empty blocks that mark its end, in
    /// a header, in what an entry holds, or after a header that says more
    /// of an entry that does not follow.
    Truncated,
    /// An entry is of a type this reader does not know the layout of, a
    /// sparse file among them.
    Unsupported,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooManyEntries { .. } => "too_many_entries",
            Self::EntryTooLarge { .. } => "entry_too_large",
            Self::TooLarge { .. } => "too_large",
            Self::PathTooLong { .. } => "path_too_long",
            Self::TooDeep { .. } => "too_deep",
            Self::Absolute => "absolute",
            Self::Parent => "parent",
            Self::Backslash => "backslash",
            Self::Nul => "nul",
            Self::EmptyPath => "empty_path",
            Self::NotText => "not_text",
            Self::Checksum => "checksum",
            Self::Header => "header",
            Self::Truncated => "truncated",
            Self::Unsupported => "unsupported",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyEntries { most } => {
                write!(f, "the archive holds more entries than {most}")
            }
            Self::EntryTooLarge { most } => write!(f, "an entry holds more bytes than {most}"),
            Self::TooLarge { most } => {
                write!(f, "the entries hold more bytes together than {most}")
            }
            Self::PathTooLong { most } => write!(f, "a path is longer in bytes than {most}"),
            Self::TooDeep { most } => write!(f, "a path has more segments than {most}"),
            Self::Absolute => f.write_str("a path starts at the root of a file system"),
            Self::Parent => f.write_str("a path climbs through `..`"),
            Self::Backslash => f.write_str("a path holds a backslash"),
            Self::Nul => f.write_str("a path holds a NUL"),
            Self::EmptyPath => f.write_str("a path names nothing"),
            Self::NotText => f.write_str("a path is not UTF-8"),
            Self::Checksum => f.write_str("a header's checksum is not the sum of its bytes"),
            Self::Header => f.write_str("a header is not written as tar writes one"),
            Self::Truncated => f.write_str("the archive ends before its end is marked"),
            Self::Unsupported => f.write_str("an entry is of a type that is not read"),
        }
    }
}

/// Why bytes are not a tar archive this reader takes, and at which header.
///
/// It holds nothing of the archive: a path in one is a stranger's text,
/// and an error is the thing most often printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    header: usize,
}

impl Error {
    /// A refusal at the header numbered `header`.
    pub(crate) const fn at(kind: Kind, header: usize) -> Self {
        Self { kind, header }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// The name of what is wrong, as [`Kind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The header it was found at, counted from 1 and counting every
    /// header, those that say more of the entry after them too. For an
    /// archive that ends early it is the last header read, which is 0
    /// where none was.
    #[must_use]
    pub const fn header(&self) -> usize {
        self.header
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "header {}: {}", self.header, self.kind)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_has_a_kind_a_header_and_a_message() {
        let cases = [
            (
                Kind::TooManyEntries { most: 2 },
                "too_many_entries",
                "the archive holds more entries than 2",
            ),
            (
                Kind::EntryTooLarge { most: 3 },
                "entry_too_large",
                "an entry holds more bytes than 3",
            ),
            (
                Kind::TooLarge { most: 4 },
                "too_large",
                "the entries hold more bytes together than 4",
            ),
            (
                Kind::PathTooLong { most: 5 },
                "path_too_long",
                "a path is longer in bytes than 5",
            ),
            (
                Kind::TooDeep { most: 6 },
                "too_deep",
                "a path has more segments than 6",
            ),
            (
                Kind::Absolute,
                "absolute",
                "a path starts at the root of a file system",
            ),
            (Kind::Parent, "parent", "a path climbs through `..`"),
            (Kind::Backslash, "backslash", "a path holds a backslash"),
            (Kind::Nul, "nul", "a path holds a NUL"),
            (Kind::EmptyPath, "empty_path", "a path names nothing"),
            (Kind::NotText, "not_text", "a path is not UTF-8"),
            (
                Kind::Checksum,
                "checksum",
                "a header's checksum is not the sum of its bytes",
            ),
            (
                Kind::Header,
                "header",
                "a header is not written as tar writes one",
            ),
            (
                Kind::Truncated,
                "truncated",
                "the archive ends before its end is marked",
            ),
            (
                Kind::Unsupported,
                "unsupported",
                "an entry is of a type that is not read",
            ),
        ];
        for (at, (kind, name, message)) in cases.into_iter().enumerate() {
            let error = Error::at(kind, at);
            assert_eq!(error.kind(), name);
            assert_eq!(error.reason(), kind);
            assert_eq!(error.header(), at);
            assert_eq!(error.to_string(), format!("header {at}: {message}"));
        }
    }
}

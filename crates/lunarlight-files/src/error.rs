//! Why a path is refused.

use lunarlight_said::Message;

use crate::messages;

/// Why a path does not name a file below its directory.
///
/// Each holds a number at most and nothing of the path, so any of them may
/// be printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// It leaves the directory: it starts at the root of a file system,
    /// holds a `\` that is not read as a separator, or climbs through `..`,
    /// as `lunarlight_glob::stays_below` says, whose error this holds.
    Leaves(lunarlight_glob::Error),
    /// Once its empty and `.` segments are passed over, it names nothing
    /// but the directory itself, which is no file; or, read with
    /// [`Below::or_root`](crate::Below::or_root), which takes the directory
    /// itself, it is empty.
    Empty,
    /// A segment holds a NUL, which no file system takes in a name and
    /// which ends the name early where it is handed to the platform.
    Nul {
        /// Which segment, from 0, among those that are kept.
        at: usize,
    },
    /// A segment is not a name every file system takes, and the path was
    /// read with [`Names::Portable`](crate::Names::Portable) or
    /// [`Names::Everywhere`](crate::Names::Everywhere); or not one
    /// Windows takes, and it was read with
    /// [`Separators::Both`](crate::Separators::Both).
    Unportable {
        /// Which segment, from 0, among those that are kept.
        at: usize,
    },
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects. A path that
    /// leaves is the kind `lunarlight_glob` gives it: `absolute`, `backslash`
    /// or `parent`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Leaves(left) => left.kind(),
            Self::Empty => "empty",
            Self::Nul { .. } => "nul",
            Self::Unportable { .. } => "unportable",
        }
    }
}

impl Error {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Leaves(left) => messages::path_leaves(left),
            Self::Empty => messages::path_empty(),
            Self::Nul { at } => messages::path_nul(*at),
            Self::Unportable { at } => messages::path_unportable(*at),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

impl From<lunarlight_glob::Error> for Error {
    fn from(left: lunarlight_glob::Error) -> Self {
        Self::Leaves(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_kind_and_says_what_is_wrong() {
        for (error, kind, said) in [
            (
                Error::Leaves(lunarlight_glob::Error::Parent),
                "parent",
                "leaves its directory: a segment of it is `..`",
            ),
            (
                Error::from(lunarlight_glob::Error::Absolute),
                "absolute",
                "root of a file system",
            ),
            (Error::Empty, "empty", "its directory itself"),
            (
                Error::Nul { at: 2 },
                "nul",
                "segment 2 of the path holds a NUL",
            ),
            (
                Error::Unportable { at: 0 },
                "unportable",
                "segment 0 of the path is not a name every file system takes",
            ),
        ] {
            assert_eq!(error.kind(), kind);
            assert!(error.to_string().contains(said), "{error}");
        }
        for (error, id) in [
            (
                Error::Leaves(lunarlight_glob::Error::Parent),
                "files.path.leaves",
            ),
            (Error::Empty, "files.path.empty"),
            (Error::Nul { at: 2 }, "files.path.nul"),
            (Error::Unportable { at: 0 }, "files.path.unportable"),
        ] {
            assert_eq!(lunarlight_said::Says::said(&error).id(), id);
        }
    }
}

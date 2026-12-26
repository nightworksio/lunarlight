//! Why three texts are not merged.

use std::fmt;

/// One of the three texts of a merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Version {
    /// The text both sides started from.
    Base,
    /// The text of the side the merge is made for.
    Ours,
    /// The text of the side that is merged in.
    Theirs,
}

impl Version {
    /// Every version, in the order a merge reads them.
    pub const ALL: [Self; 3] = [Self::Base, Self::Ours, Self::Theirs];

    /// The version's name, in lower case: `base`, `ours` or `theirs`, the
    /// same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Ours => "ours",
            Self::Theirs => "theirs",
        }
    }
}

/// The version's [`name`](Version::name).
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What is wrong with the texts.
///
/// None holds a part of a text: a text may be anything its author wrote, a
/// credential included, and an error is the thing most often printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// A text has more lines than are merged.
    TooManyLines {
        /// The most lines of a text merged.
        most: usize,
    },
    /// A side differs from the base by more lines than are merged.
    TooManyEdits {
        /// The most lines a side may differ by.
        most: usize,
    },
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooManyLines { .. } => "too_many_lines",
            Self::TooManyEdits { .. } => "too_many_edits",
        }
    }

    /// The limit the texts passed.
    #[must_use]
    pub const fn most(self) -> usize {
        match self {
            Self::TooManyLines { most } | Self::TooManyEdits { most } => most,
        }
    }
}

/// What is wrong, without which text or how much: `a text has more lines
/// than are merged`.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooManyLines { .. } => "a text has more lines than are merged",
            Self::TooManyEdits { .. } => {
                "a side differs from the base by more lines than are merged"
            }
        })
    }
}

/// Why three texts were refused, and which of them it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    version: Version,
}

impl Error {
    /// The error of `kind`, about `version`. The merge makes its own; a
    /// caller makes one to hold a refusal it was told of, or to test what
    /// it does with one.
    #[must_use]
    pub const fn new(kind: Kind, version: Version) -> Self {
        Self { kind, version }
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

    /// The text it is about: the one with too many lines, or the side that
    /// differs from the base by too many.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }
}

/// `ours: a text has more lines than are merged, which is 3 lines`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}, which is ", self.version, self.kind)?;
        match self.kind.most() {
            1 => f.write_str("1 line"),
            most => write!(f, "{most} lines"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_says_what_which_text_and_how_much() {
        let cases = [
            (
                Error::new(Kind::TooManyLines { most: 3 }, Version::Ours),
                "too_many_lines",
                "ours: a text has more lines than are merged, which is 3 lines",
            ),
            (
                Error::new(Kind::TooManyLines { most: 1 }, Version::Base),
                "too_many_lines",
                "base: a text has more lines than are merged, which is 1 line",
            ),
            (
                Error::new(Kind::TooManyEdits { most: 0 }, Version::Theirs),
                "too_many_edits",
                "theirs: a side differs from the base by more lines than are merged, which is 0 lines",
            ),
        ];
        for (error, kind, message) in cases {
            assert_eq!(error.kind(), kind);
            assert_eq!(error.reason().name(), kind);
            assert_eq!(error.to_string(), message);
            let boxed: Box<dyn std::error::Error> = Box::new(error);
            assert_eq!(boxed.to_string(), message);
        }
        let error = Error::new(Kind::TooManyEdits { most: 7 }, Version::Theirs);
        assert_eq!(error.version(), Version::Theirs);
        assert_eq!(error.reason().most(), 7);
        assert_eq!(Version::ALL.map(Version::name), ["base", "ours", "theirs"]);
    }
}

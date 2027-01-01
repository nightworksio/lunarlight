//! Why a list of rows or of tabs is refused.

use lunarlight_said::Message;

use crate::messages;

/// What is wrong with a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// It has nothing in it, and tabs show one always.
    Empty,
    /// A key is in it twice, so it names no one row.
    Twice,
    /// It has more rows than are held.
    Many,
}

impl Kind {
    /// The kind's name, in `snake_case`: the word a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Twice => "twice",
            Self::Many => "many",
        }
    }

    /// What is wrong, without where.
    const fn message(self) -> Message<'static> {
        match self {
            Self::Empty => messages::kind_empty(),
            Self::Twice => messages::kind_twice(),
            Self::Many => messages::kind_many(),
        }
    }
}

lunarlight_said::says!(Kind);

/// A list that is refused. It holds no key: one may be anything, a person's
/// address among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    at: Option<usize>,
}

impl Error {
    /// The refusal of a list for `kind`, at the place `at` where it has one.
    pub(crate) const fn new(kind: Kind, at: Option<usize>) -> Self {
        Self { kind, at }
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

    /// The place of the second of two keys that are the same, from nought.
    #[must_use]
    pub const fn at(&self) -> Option<usize> {
        self.at
    }

    /// `a key is in the list twice, at 3`.
    fn message(&self) -> Message<'_> {
        match self.at {
            Some(at) => messages::placed(&self.kind, at),
            None => self.kind.message(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

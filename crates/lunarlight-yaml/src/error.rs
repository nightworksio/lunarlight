//! Why a text is not read, and where.

use std::fmt;

use lunarlight_lines::{Ends, Place};

/// What is wrong.
///
/// None of them holds a part of the document. A document may hold anything
/// its author wrote, a credential included, and an error is the thing most
/// often printed. [`Error::at`] says where to look instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The text is not YAML: an indentation that fits nothing, a flow
    /// collection left open, an escape that is none, an alias to an anchor
    /// that was never set, a tag whose handle no directive declares.
    Syntax,
    /// The text holds no document: it is empty, or it is comments alone.
    Empty,
    /// The text holds more than one document where one was asked for.
    Documents,
    /// A value or a key is written with a tag, such as `!!str`, `!!binary`
    /// or `!custom`. No tag is read: a value is what the core schema says it
    /// is, and a document that asks for another type is not guessed at.
    Tag,
    /// A mapping has a merge key, `<<` written plainly. Merging is a type of
    /// YAML 1.1 that the core schema of 1.2 does not have, and readers
    /// disagree on what it says. Written in quotes, `"<<"` is a key like any
    /// other.
    MergeKey,
    /// A mapping's key is not a scalar written there: it is a sequence, a
    /// mapping, or an alias.
    Key,
    /// A mapping has a key twice. YAML asks for each key once, and readers
    /// differ on which value of two they keep.
    DuplicateKey,
    /// An alias names the value it is written inside, which would be a
    /// value that holds itself.
    Alias,
    /// A plain scalar is written as an integer that 64 bits do not hold.
    /// Written in quotes, it is kept as text.
    Overflow,
    /// The text is longer than the caller allows.
    TooLarge {
        /// The most bytes the caller allows.
        limit: usize,
    },
    /// Sequences and mappings nest deeper than the caller allows, each
    /// alias counted as the value it names.
    TooDeep {
        /// The deepest the caller allows.
        limit: usize,
    },
    /// The text holds more values than the caller allows, each alias
    /// counted as the value it names.
    TooMany {
        /// The most values the caller allows.
        limit: usize,
    },
    /// The values of the text say more than the caller allows a text to be
    /// long, each alias counted as the value it names.
    TooLong {
        /// The most bytes the caller allows.
        limit: usize,
    },
    /// A path to edit names a key or an index the text does not have, or a
    /// value written as nothing that a new one has no place after: a key
    /// with no `:` after it, as `? a` and `{a}` are written, or the value of
    /// a document that says nothing. A key that is not there is added only
    /// where it is asked for, and an item never is.
    NoPath,
    /// A path to edit steps into a scalar, or names an item of a sequence
    /// by what is no index.
    Mismatch,
    /// A path to edit names a sequence or a mapping, where only a scalar is
    /// written over.
    NotScalar,
    /// A path to edit reaches its value through an alias or an anchor: a
    /// change there would change every value that names it too.
    Shared,
    /// A key would be added to a flow mapping, such as `{a: 1}`. Keys are
    /// added to a block mapping alone, each in a line of its own.
    Flow,
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Empty => "empty",
            Self::Documents => "documents",
            Self::Tag => "tag",
            Self::MergeKey => "merge_key",
            Self::Key => "key",
            Self::DuplicateKey => "duplicate_key",
            Self::Alias => "alias",
            Self::Overflow => "overflow",
            Self::TooLarge { .. } => "too_large",
            Self::TooDeep { .. } => "too_deep",
            Self::TooMany { .. } => "too_many",
            Self::TooLong { .. } => "too_long",
            Self::NoPath => "no_path",
            Self::Mismatch => "mismatch",
            Self::NotScalar => "not_scalar",
            Self::Shared => "shared",
            Self::Flow => "flow",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax => f.write_str("the text is not YAML"),
            Self::Empty => f.write_str("the text holds no document"),
            Self::Documents => f.write_str("the text holds more than one document"),
            Self::Tag => f.write_str("a value is written with a tag"),
            Self::MergeKey => f.write_str("a mapping has a merge key"),
            Self::Key => f.write_str("a key is not a scalar"),
            Self::DuplicateKey => f.write_str("a mapping has a key twice"),
            Self::Alias => f.write_str("an alias names the value it is inside"),
            Self::Overflow => f.write_str("an integer is larger than 64 bits hold"),
            Self::TooLarge { limit } => write!(f, "the text is longer than {limit} bytes"),
            Self::TooDeep { limit } => write!(
                f,
                "the text nests deeper than {limit} once its aliases are expanded"
            ),
            Self::TooMany { limit } => write!(
                f,
                "the text holds more than {limit} values once its aliases are expanded"
            ),
            Self::TooLong { limit } => write!(
                f,
                "the values say more than {limit} bytes once the aliases are expanded"
            ),
            Self::NoPath => f.write_str("the path names no value"),
            Self::Mismatch => f.write_str("the path steps into a value of another kind"),
            Self::NotScalar => f.write_str("the path names a sequence or a mapping"),
            Self::Shared => f.write_str("the path reaches its value through an alias or an anchor"),
            Self::Flow => f.write_str("a key would be added to a flow mapping"),
        }
    }
}

/// Why a text was refused, and where.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    place: Place,
}

impl Error {
    /// The error of `kind` at byte `at` of `text`.
    pub(crate) fn new(kind: Kind, text: &str, at: usize) -> Self {
        Self {
            kind,
            place: Place::new(text, Ends::All, at),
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

    /// Where it is, in bytes from the start of the text: the start of the
    /// value, the key, the alias or the document that is refused, the end
    /// of a text that holds no document, or where the text passes its
    /// size. For a text that is not YAML, where the parser stopped.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.place.offset()
    }

    /// The line [`at`](Self::at) is on, counted from one. A line ends at
    /// `\n`, `\r\n` or `\r`, the line breaks of YAML 1.2.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.place.line()
    }
}

/// `line 3: a mapping has a key twice`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.kind)
    }
}

/// The kind, the byte and the line, each a field of its own, as a log reads
/// them.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("at", &self.place.offset())
            .field("line", &self.place.line())
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;

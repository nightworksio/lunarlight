//! Why a text is not read, and where.

use lunarlight_lines::{Ends, Reason, Refusal};
use lunarlight_said::Message;

use crate::messages;

/// What is wrong. None of them holds a part of the document, as no
/// [`Reason`] does.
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
    /// or `!custom`, and refused unless [`Options::tags`](crate::Options::tags)
    /// takes a scalar's: a value is what the core schema says it is, and a
    /// document that asks for another type is not guessed at. A
    /// [`Scalar::Tagged`](crate::Scalar::Tagged) is not written there either,
    /// nor anywhere with a tag that YAML does not write one as.
    Tag,
    /// A mapping has a merge key, `<<` written plainly. Merging is a type of
    /// YAML 1.1 that the core schema of 1.2 does not have, and readers
    /// disagree on what it says. Written in quotes, `"<<"` is a key like any
    /// other, and so is a plain one where
    /// [`Options::merge_keys`](crate::Options::merge_keys) reads it as
    /// [`MergeKeys::Plain`](crate::MergeKeys::Plain).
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
    /// by what is no index, or names what is no sequence where an item is
    /// added or taken out. A null is taken for an empty one where an item or
    /// a key is added.
    Mismatch,
    /// A path to edit names a sequence or a mapping, where only a scalar is
    /// written over.
    NotScalar,
    /// A path to edit reaches its value through an alias or an anchor: a
    /// change there would change every value that names it too. An item with
    /// an anchor in it is not taken out either.
    Shared,
    /// A key would be added to a flow mapping, such as `{a: 1}`. Keys are
    /// added to a block mapping alone, each in a line of its own.
    Flow,
    /// An item cannot be added to a sequence, or taken out of it, where it
    /// stands with every other value as it is: a comment beside it would be
    /// read as a line of the block above it, or is not its own and would go
    /// with it.
    Layout,
    /// A key would be added that is written, its quotes among them, in more
    /// than 1024 characters. A reader takes no longer one for a key on its
    /// line, and would read the text as no YAML, which the caller's is: the
    /// edit is refused before anything is written, where the key would be
    /// added.
    LongKey,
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
            Self::Layout => "layout",
            Self::LongKey => "long_key",
        }
    }
}

impl Kind {
    /// What it says, as a message, for a reader that says it within one of its
    /// own.
    #[must_use]
    pub fn message(self) -> Message<'static> {
        match self {
            Self::Syntax => messages::kind_syntax(),
            Self::Empty => messages::kind_empty(),
            Self::Documents => messages::kind_documents(),
            Self::Tag => messages::kind_tag(),
            Self::MergeKey => messages::kind_merge_key(),
            Self::Key => messages::kind_key(),
            Self::DuplicateKey => messages::kind_duplicate_key(),
            Self::Alias => messages::kind_alias(),
            Self::Overflow => messages::kind_overflow(),
            Self::TooLarge { limit } => lunarlight_said::refused::text_too_long(limit).into(),
            Self::TooDeep { limit } => messages::kind_too_deep(limit),
            Self::TooMany { limit } => messages::kind_too_many(limit),
            Self::TooLong { limit } => messages::kind_too_long(limit),
            Self::NoPath => messages::kind_no_path(),
            Self::Mismatch => messages::kind_mismatch(),
            Self::NotScalar => messages::kind_not_scalar(),
            Self::Shared => messages::kind_shared(),
            Self::Flow => messages::kind_flow(),
            Self::Layout => messages::kind_layout(),
            Self::LongKey => messages::kind_long_key(),
        }
    }
}

lunarlight_said::says!(Kind);

/// A line of YAML ends at `\n`, `\r\n` or `\r`, the line breaks of YAML
/// 1.2.
impl Reason for Kind {
    const ENDS: Ends = Ends::All;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

/// Why a text was refused, or an edit not made, and where:
/// `line 3: a mapping has a key twice`.
///
/// [`at`](Refusal::at) is the start of the value, the key, the alias or
/// the document that is refused, the end of a text that holds no document,
/// or where the text passes its size. For a text that is not YAML, it is
/// where the parser stopped.
pub type Error = Refusal<Kind>;

#[cfg(test)]
mod tests;

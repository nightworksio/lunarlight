//! Why the placeholders of a message cannot be told.

use std::fmt;

use super::{MOST_BYTES, MOST_PLACEHOLDERS};
use crate::{ErrorKind, Span};

/// A message whose placeholders cannot be told, and where it goes wrong.
///
/// The place is in bytes of the message. Only the first thing that is
/// wrong is said: a placeholder that is not closed leaves the rest of the
/// message unread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceholderError {
    pub(crate) reason: PlaceholderErrorKind,
    pub(crate) span: Span,
}

/// Why the placeholders of a message cannot be told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum PlaceholderErrorKind {
    /// The message is longer than [`MOST_BYTES`].
    TooLong,
    /// The message has more than [`MOST_PLACEHOLDERS`] placeholders.
    TooMany,
    /// The placeholder names an argument past [`MOST_PLACEHOLDERS`].
    TooLarge,
    /// The placeholder opens and the message ends before it is closed.
    Unterminated,
    /// The placeholder ends in a character its syntax gives no meaning.
    UnknownConversion,
    /// The message takes some arguments by their place and others one after
    /// another, or by their name, which its syntax does not allow.
    MixedArguments,
    /// The Android string takes more than one argument and does not say
    /// the place of each, so a translation cannot put them in another
    /// order.
    NotPositional,
    /// The placeholder names argument 0 in a syntax that counts from 1.
    BadPosition,
    /// The placeholder names nothing.
    EmptyName,
    /// The placeholder has a character no name of its syntax may have.
    BadName,
    /// The escape is not one its syntax has.
    BadEscape,
    /// A `}` closes nothing.
    UnmatchedBrace,
    /// The template changes its delimiters, after which the rest is read
    /// another way.
    SetDelimiters,
    /// The placeholder is within one within another, deeper than its syntax
    /// reads.
    TooDeep,
    /// The ICU or MF2 message cannot be read: the first of the errors
    /// [`Message::parse`](crate::Message::parse) gives.
    Message(ErrorKind),
}

impl PlaceholderErrorKind {
    /// The name it has in every language, in `snake_case`. That of a message
    /// that cannot be read is the name of its error.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::TooMany => "too_many",
            Self::TooLarge => "too_large",
            Self::Unterminated => "unterminated",
            Self::UnknownConversion => "unknown_conversion",
            Self::MixedArguments => "mixed_arguments",
            Self::NotPositional => "not_positional",
            Self::BadPosition => "bad_position",
            Self::EmptyName => "empty_name",
            Self::BadName => "bad_name",
            Self::BadEscape => "bad_escape",
            Self::UnmatchedBrace => "unmatched_brace",
            Self::SetDelimiters => "set_delimiters",
            Self::TooDeep => "too_deep",
            Self::Message(kind) => kind.name(),
        }
    }
}

impl fmt::Display for PlaceholderErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = match self {
            Self::TooLong => {
                return write!(f, "the message is longer than {MOST_BYTES} bytes");
            }
            Self::TooMany => {
                return write!(
                    f,
                    "the message has more than {MOST_PLACEHOLDERS} placeholders"
                );
            }
            Self::TooLarge => {
                return write!(
                    f,
                    "the placeholder names an argument past {MOST_PLACEHOLDERS}"
                );
            }
            Self::Message(kind) => return kind.fmt(f),
            Self::Unterminated => "the placeholder is not closed",
            Self::UnknownConversion => "the placeholder ends in no conversion its syntax has",
            Self::MixedArguments => {
                "the message takes arguments both by their place and in their order or by name"
            }
            Self::NotPositional => {
                "the string takes more than one argument, and not each by its place"
            }
            Self::BadPosition => "the placeholder names argument 0, and the first is 1",
            Self::EmptyName => "the placeholder names nothing",
            Self::BadName => "the placeholder has a character no name may have",
            Self::BadEscape => "the escape is not one the syntax has",
            Self::UnmatchedBrace => "the brace closes nothing",
            Self::SetDelimiters => "the template changes its delimiters",
            Self::TooDeep => "the placeholder is within others deeper than the syntax reads",
        };
        f.write_str(words)
    }
}

impl PlaceholderError {
    /// Why, in `snake_case`: the [`name`](PlaceholderErrorKind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> PlaceholderErrorKind {
        self.reason
    }

    /// The bytes it is about.
    #[must_use]
    pub fn span(&self) -> Span {
        self.span.clone()
    }
}

impl fmt::Display for PlaceholderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at byte {})", self.reason, self.span.start)
    }
}

impl std::error::Error for PlaceholderError {}

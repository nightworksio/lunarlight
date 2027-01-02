//! Why the placeholders of a message cannot be told.

use lunarlight_lines::Place;

use super::{MOST_BYTES, MOST_PLACEHOLDERS};
use crate::place::ENDS;
use crate::{ErrorKind, Span, messages};

/// A message whose placeholders cannot be told, and where it goes wrong:
/// the [`Place`] of the first byte it is about, and the byte after the
/// last.
///
/// The place is in bytes of the message, on the line `\n`, `\r\n` and a
/// lone `\r` put it on. Only the first thing that is wrong is said: a
/// placeholder that is not closed leaves the rest of the message unread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceholderError {
    pub(crate) reason: PlaceholderErrorKind,
    pub(crate) place: Place,
    pub(crate) end: usize,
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

impl PlaceholderErrorKind {
    fn message(self) -> lunarlight_said::Message<'static> {
        match self {
            Self::TooLong => messages::placeholder_too_long(MOST_BYTES),
            Self::TooMany => messages::placeholder_too_many(MOST_PLACEHOLDERS),
            Self::TooLarge => messages::placeholder_too_large(MOST_PLACEHOLDERS),
            Self::Unterminated => messages::placeholder_unterminated(),
            Self::UnknownConversion => messages::placeholder_unknown_conversion(),
            Self::MixedArguments => messages::placeholder_mixed_arguments(),
            Self::NotPositional => messages::placeholder_not_positional(),
            Self::BadPosition => messages::placeholder_bad_position(),
            Self::EmptyName => messages::placeholder_empty_name(),
            Self::BadName => messages::placeholder_bad_name(),
            Self::BadEscape => messages::placeholder_bad_escape(),
            Self::UnmatchedBrace => messages::placeholder_unmatched_brace(),
            Self::SetDelimiters => messages::placeholder_set_delimiters(),
            Self::TooDeep => messages::placeholder_too_deep(),
            Self::Message(kind) => kind.message(),
        }
    }
}

lunarlight_said::says!(PlaceholderErrorKind);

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

    /// Where it is: its first byte, and the line that byte is on.
    #[must_use]
    pub const fn place(&self) -> Place {
        self.place
    }

    /// The bytes it is about: from its [`place`](Self::place) to the byte
    /// after the last.
    #[must_use]
    pub const fn span(&self) -> Span {
        self.place.offset()..self.end
    }
}

impl PlaceholderError {
    /// The error `reason` about the bytes `span` of `text`.
    pub(super) fn new(reason: PlaceholderErrorKind, span: &Span, text: &str) -> Self {
        Self {
            reason,
            place: Place::new(text, ENDS, span.start),
            end: span.end,
        }
    }

    fn message(&self) -> lunarlight_said::Message<'_> {
        lunarlight_lines::on_line(self.place.line(), &self.reason)
    }
}

lunarlight_said::says!(PlaceholderError);

impl std::error::Error for PlaceholderError {}

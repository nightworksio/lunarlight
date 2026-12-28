//! Why a text was not marked.

use lunarlight_said::Message;

use crate::MOST_NAME;
use crate::messages;

/// Why a text was not marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The name is empty.
    NoName,
    /// The name is longer than [`MOST_NAME`].
    NameTooLong,
    /// A part starts before the one before it ends, ends before it starts
    /// or past the text, or starts or ends within a character.
    PartOutOfPlace,
}

impl Error {
    /// Why, in `snake_case`, the same in every language.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::NoName => "no_name",
            Self::NameTooLong => "name_too_long",
            Self::PartOutOfPlace => "part_out_of_place",
        }
    }
}

impl Error {
    fn message(self) -> Message<'static> {
        match self {
            Self::NoName => messages::no_name(),
            Self::NameTooLong => messages::name_too_long(MOST_NAME),
            Self::PartOutOfPlace => messages::part_out_of_place(),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

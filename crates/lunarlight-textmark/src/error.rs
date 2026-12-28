//! Why a text was not marked.

use std::fmt;

use crate::MOST_NAME;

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

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoName => f.write_str("a text is marked with a name, and this one is empty"),
            Self::NameTooLong => write!(f, "a name is {MOST_NAME} bytes at most"),
            Self::PartOutOfPlace => f.write_str(
                "the parts to mark are in order, within the text and between its characters",
            ),
        }
    }
}

impl std::error::Error for Error {}

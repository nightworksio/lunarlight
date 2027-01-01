//! Why a queue in a key-value store cannot be made.

use lunarlight_said::Message;

use crate::messages;
use crate::table::NoVisibility;

/// Why a queue in a key-value store cannot be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unkept {
    /// A message would be claimed for no time, as [`NoVisibility`] says.
    NoVisibility,
    /// It is not known that one of the consumers that claim a message at once
    /// gets it: the store's host does not promise that of several writers that
    /// expect the same, one wins.
    Unproven,
}

impl Unkept {
    /// The kind's name, in `snake_case`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NoVisibility => NoVisibility.kind(),
            Self::Unproven => "unproven",
        }
    }
}

impl Unkept {
    const fn message(self) -> Message<'static> {
        match self {
            Self::NoVisibility => messages::no_visibility(),
            Self::Unproven => messages::unproven(),
        }
    }
}

lunarlight_said::says!(Unkept);

impl std::error::Error for Unkept {}

impl From<NoVisibility> for Unkept {
    fn from(_: NoVisibility) -> Self {
        Self::NoVisibility
    }
}

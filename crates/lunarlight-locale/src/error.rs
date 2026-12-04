//! Why a text is not a language tag, or not one that can be used.

use std::fmt;

/// Why a text is not a language tag.
///
/// It may hold a part of the text, which can be anything: the message
/// escapes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagError {
    /// The text is longer than [`Tag::LONGEST`](crate::Tag::LONGEST).
    TooLong,
    /// The subtag cannot be where it is.
    Malformed {
        /// The subtag, which is empty where two hyphens meet.
        subtag: String,
    },
    /// The variant or the extension is there twice.
    Repeated {
        /// The variant, or the letter or digit of the extension.
        subtag: String,
    },
    /// The subtag is not in the registry, or not as what it is used for. Only
    /// [`Tag::validate`](crate::Tag::validate) refuses a tag for this.
    Unregistered {
        /// The subtag.
        subtag: String,
    },
}

impl TagError {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::Malformed { .. } => "malformed",
            Self::Repeated { .. } => "repeated",
            Self::Unregistered { .. } => "unregistered",
        }
    }
}

impl fmt::Display for TagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => write!(
                f,
                "the language tag is longer than {} bytes",
                crate::Tag::LONGEST
            ),
            Self::Malformed { subtag } => {
                write!(f, "{subtag:?} cannot be where it is in a language tag")
            }
            Self::Repeated { subtag } => write!(f, "{subtag:?} is in the language tag twice"),
            Self::Unregistered { subtag } => {
                write!(f, "{subtag:?} is not in the registry of language subtags")
            }
        }
    }
}

impl std::error::Error for TagError {}

#[cfg(test)]
mod tests;

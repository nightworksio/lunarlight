//! Why a text is not a language tag, or not one that can be used.

use lunarlight_said::Message;

use crate::messages;

/// Why a text is not a language tag.
///
/// It may hold a part of the text, which can be anything: the message
/// escapes it, and what the error says in no language keeps it private.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TagError {
    /// The text is longer than [`Tag::MOST_BYTES`](crate::Tag::MOST_BYTES).
    TooLong,
    /// The bytes are not UTF-8, so no text was read from them. Only a
    /// reader of bytes refuses for this, and only bytes within
    /// [`Tag::MOST_BYTES`](crate::Tag::MOST_BYTES): longer ones are
    /// [`TooLong`](Self::TooLong) whatever they hold.
    NotUtf8,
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
    /// The part cannot be said both in a language tag and in the other
    /// system's spelling: a part of a tag that system has no place for, or a
    /// part of its spelling, such as the currency of gettext's `@euro`, that
    /// no tag holds. Only a [`Spelling`](crate::Spelling) refuses for this.
    Unspellable {
        /// The part, as the side it was found on writes it.
        part: String,
    },
    /// CLDR knows no likely script or region for the language. Only
    /// [`Tag::maximize`](crate::Tag::maximize) and
    /// [`Tag::minimize`](crate::Tag::minimize) refuse a tag for this.
    NoLikelySubtags {
        /// The language.
        language: String,
    },
}

impl TagError {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::NotUtf8 => "not_utf8",
            Self::Malformed { .. } => "malformed",
            Self::Repeated { .. } => "repeated",
            Self::Unregistered { .. } => "unregistered",
            Self::Unspellable { .. } => "unspellable",
            Self::NoLikelySubtags { .. } => "no_likely_subtags",
        }
    }
}

impl TagError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::TooLong => messages::tag_too_long(crate::Tag::MOST_BYTES),
            Self::NotUtf8 => messages::tag_not_utf8(),
            Self::Malformed { subtag } => messages::tag_malformed(subtag),
            Self::Repeated { subtag } => messages::tag_repeated(subtag),
            Self::Unregistered { subtag } => messages::tag_unregistered(subtag),
            Self::Unspellable { part } => messages::tag_unspellable(part),
            Self::NoLikelySubtags { language } => messages::tag_no_likely_subtags(language),
        }
    }
}

lunarlight_said::says!(TagError);

impl std::error::Error for TagError {}

#[cfg(test)]
mod tests;

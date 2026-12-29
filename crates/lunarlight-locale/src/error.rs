//! Why a text is not a language tag, or not one that can be used.

use std::fmt;

use lunarlight_said::Message;

use crate::messages;

/// Why a text is not a language tag.
///
/// It may hold a part of the text, which can be anything. The part is what
/// makes the sentence useful, so it is kept, and it is bounded: no tag longer
/// than [`Tag::MOST_BYTES`](crate::Tag::MOST_BYTES) is read. The message
/// escapes it, what the error says in no language keeps it private, and its
/// `Debug` gives only the part's length, since a log takes `{:?}` of
/// whatever it is handed.
#[derive(Clone, PartialEq, Eq)]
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
    /// The part of the text the error holds, if it holds one.
    fn part(&self) -> Option<&str> {
        match self {
            Self::TooLong | Self::NotUtf8 => None,
            Self::Malformed { subtag }
            | Self::Repeated { subtag }
            | Self::Unregistered { subtag } => Some(subtag),
            Self::Unspellable { part } => Some(part),
            Self::NoLikelySubtags { language } => Some(language),
        }
    }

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

/// The kind and the length of the part in bytes, each a field of its own, and
/// never the part.
impl fmt::Debug for TagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = f.debug_struct("TagError");
        out.field("kind", &self.kind());
        if let Some(part) = self.part() {
            out.field("part_bytes", &part.len());
        }
        out.finish()
    }
}

impl std::error::Error for TagError {}

#[cfg(test)]
mod tests;

//! Why bytes are not one CBOR item in deterministic form.

use lunarlight_said::Message;

use crate::messages;

/// Why bytes are not one CBOR item in deterministic form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The bytes are more than [`Limits`](crate::Limits) lets be read, and
    /// none of them was.
    TooLong {
        /// The most bytes read.
        most: usize,
    },
    /// The bytes end inside an item: its head, its string, or the items a
    /// map or an array says it holds.
    Truncated,
    /// A head's additional information is 28, 29 or 30, which RFC 8949
    /// reserves.
    Reserved,
    /// A head gives no length, and the item is ended by a break: a length
    /// is given before an item in deterministic form, so that one is read
    /// without looking for its end.
    Indefinite,
    /// A head's number is written in more bytes than it needs, a second
    /// spelling of the same item.
    NotMinimal,
    /// The item is tagged.
    Tag,
    /// The item is a floating-point number.
    Float,
    /// The item is a simple value other than `false`, `true` and `null`.
    Simple,
    /// The item is text that is not UTF-8.
    Utf8,
    /// A map or an array is nested deeper than is read.
    Depth {
        /// The deepest maps and arrays are read.
        most: usize,
    },
    /// The bytes hold more items than are read.
    Items {
        /// The most items read.
        most: usize,
    },
    /// A map's key is written before the key it follows, as bytes compare.
    Unsorted,
    /// A map's key is the key before it again.
    DuplicateKey,
    /// Something follows the one item.
    Trailing,
}

impl Reason {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::Truncated => "truncated",
            Self::Reserved => "reserved",
            Self::Indefinite => "indefinite",
            Self::NotMinimal => "not_minimal",
            Self::Tag => "tag",
            Self::Float => "float",
            Self::Simple => "simple",
            Self::Utf8 => "utf8",
            Self::Depth { .. } => "depth",
            Self::Items { .. } => "items",
            Self::Unsorted => "unsorted",
            Self::DuplicateKey => "duplicate_key",
            Self::Trailing => "trailing",
        }
    }

    /// The limit the bytes passed, for a reason that is one: in bytes, in
    /// levels of maps and arrays, or in items.
    #[must_use]
    pub const fn most(self) -> Option<usize> {
        match self {
            Self::TooLong { most } | Self::Depth { most } | Self::Items { most } => Some(most),
            _ => None,
        }
    }

    /// What the reason means, as a sentence without its end and without the
    /// limit that was passed.
    #[must_use]
    pub fn says(self) -> &'static str {
        // None of them takes an argument, so each is fixed.
        self.message().fixed().unwrap_or_default()
    }

    const fn message(self) -> Message<'static> {
        match self {
            Self::TooLong { .. } => messages::too_long(),
            Self::Truncated => messages::truncated(),
            Self::Reserved => messages::reserved(),
            Self::Indefinite => messages::indefinite(),
            Self::NotMinimal => messages::not_minimal(),
            Self::Tag => messages::tag(),
            Self::Float => messages::float(),
            Self::Simple => messages::simple(),
            Self::Utf8 => messages::utf8(),
            Self::Depth { .. } => messages::depth(),
            Self::Items { .. } => messages::items(),
            Self::Unsorted => messages::unsorted(),
            Self::DuplicateKey => messages::duplicate_key(),
            Self::Trailing => messages::trailing(),
        }
    }
}

lunarlight_said::says!(Reason);

impl Reason {
    /// What the reason means, and the limit that was passed for one that is
    /// one: `the CBOR is longer than is read, which is 65536 bytes`.
    fn within(self) -> Message<'static> {
        let what = self.message();
        match self {
            Self::TooLong { most } => messages::part_bytes(&what, most).into_owned(),
            Self::Depth { most } => messages::part_levels(&what, most).into_owned(),
            Self::Items { most } => messages::part_items(&what, most).into_owned(),
            _ => what,
        }
    }
}

/// Why bytes are not one CBOR item in deterministic form, and the
/// byte, counted from 0, the fault is at.
///
/// It holds nothing of the bytes, so it may be printed wherever they may
/// not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    reason: Reason,
    at: Option<usize>,
}

impl Error {
    /// The refusal of bytes longer than the `most` that are read, which
    /// names no byte.
    pub(crate) const fn too_long(most: usize) -> Self {
        Self {
            reason: Reason::TooLong { most },
            at: None,
        }
    }

    /// The refusal for `reason` at the byte `at`.
    pub(crate) const fn at(reason: Reason, at: usize) -> Self {
        Self {
            reason,
            at: Some(at),
        }
    }

    /// Why the bytes were refused.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// Its reason's name, in `snake_case`, as [`Reason::kind`] says it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.reason.kind()
    }

    /// The byte the fault is at, counted from 0: the first byte of the
    /// item at fault, or, for bytes that end inside an item's items,
    /// where the next was to begin, and for [`Reason::Trailing`] the
    /// first byte after the item. Bytes refused before they are read,
    /// [`Reason::TooLong`], name none.
    #[must_use]
    pub const fn position(&self) -> Option<usize> {
        self.at
    }
}

impl Error {
    fn message(&self) -> Message<'static> {
        let what = self.reason.within();
        match self.at {
            Some(at) => lunarlight_said::joined::at_byte(&what, at).into_owned(),
            None => what,
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;

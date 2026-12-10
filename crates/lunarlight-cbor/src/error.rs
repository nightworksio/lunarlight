//! Why bytes are not one CBOR item in CTAP2's canonical form.

use std::fmt;

/// Why bytes are not one CBOR item in CTAP2's canonical form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The bytes are more than [`Limits`](crate::Limits) lets be read, and
    /// none of them was.
    TooLong,
    /// The bytes end inside an item: its head, its string, or the items a
    /// map or an array says it holds.
    Truncated,
    /// A head's additional information is 28, 29 or 30, which RFC 8949
    /// reserves.
    Reserved,
    /// A head gives no length, and the item is ended by a break: a length
    /// is given before an item in canonical form, so that one is read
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
    Depth,
    /// The bytes hold more items than are read.
    Items,
    /// A map's key is written before the key it follows, as bytes compare.
    Unsorted,
    /// A map's key is the key before it again.
    DuplicateKey,
    /// Something follows the one item.
    Trailing,
}

impl Reason {
    /// Every reason, in the order they are declared.
    pub const ALL: [Self; 14] = [
        Self::TooLong,
        Self::Truncated,
        Self::Reserved,
        Self::Indefinite,
        Self::NotMinimal,
        Self::Tag,
        Self::Float,
        Self::Simple,
        Self::Utf8,
        Self::Depth,
        Self::Items,
        Self::Unsorted,
        Self::DuplicateKey,
        Self::Trailing,
    ];

    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::Truncated => "truncated",
            Self::Reserved => "reserved",
            Self::Indefinite => "indefinite",
            Self::NotMinimal => "not_minimal",
            Self::Tag => "tag",
            Self::Float => "float",
            Self::Simple => "simple",
            Self::Utf8 => "utf8",
            Self::Depth => "depth",
            Self::Items => "items",
            Self::Unsorted => "unsorted",
            Self::DuplicateKey => "duplicate_key",
            Self::Trailing => "trailing",
        }
    }

    /// What the reason means, as a sentence without its end.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::TooLong => "the CBOR is longer than is read",
            Self::Truncated => "the CBOR ends inside an item",
            Self::Reserved => "a head's additional information is one RFC 8949 reserves",
            Self::Indefinite => "an item's length is not given before it",
            Self::NotMinimal => "a head's number is not written in its fewest bytes",
            Self::Tag => "an item is tagged",
            Self::Float => "an item is a floating-point number",
            Self::Simple => "an item is a simple value other than false, true and null",
            Self::Utf8 => "a text is not UTF-8",
            Self::Depth => "a map or an array is nested deeper than is read",
            Self::Items => "the CBOR holds more items than are read",
            Self::Unsorted => "a map's key is written before the key it follows",
            Self::DuplicateKey => "a map's key is written twice",
            Self::Trailing => "something follows the item",
        }
    }
}

/// Why bytes are not one CBOR item in CTAP2's canonical form, and the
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
    /// The refusal of bytes longer than is read, which names no byte.
    pub(crate) const fn too_long() -> Self {
        Self {
            reason: Reason::TooLong,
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

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let says = self.reason.says();
        match self.at {
            Some(at) => write!(f, "{says}, at byte {at}"),
            None => f.write_str(says),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;

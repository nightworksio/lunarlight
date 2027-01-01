//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};

/// CBOR is the name of a way to write values as bytes.
pub(crate) const fn too_long() -> Message<'static> {
    Message::plain("cbor.too_long", "the CBOR is longer than is read")
}

/// CBOR is the name of a way to write values as bytes, and an item one value in it.
pub(crate) const fn truncated() -> Message<'static> {
    Message::plain("cbor.truncated", "the CBOR ends inside an item")
}

/// A head is the bytes an item begins with, and RFC 8949 the standard that says how one is written.
pub(crate) const fn reserved() -> Message<'static> {
    Message::plain("cbor.reserved", "a head's additional information is one RFC 8949 reserves")
}

/// An item is one value of CBOR, such as a text or a list.
pub(crate) const fn indefinite() -> Message<'static> {
    Message::plain("cbor.indefinite", "an item's length is not given before it")
}

/// A head is the bytes an item begins with.
pub(crate) const fn not_minimal() -> Message<'static> {
    Message::plain("cbor.not_minimal", "a head's number is not written in its fewest bytes")
}

/// An item is one value of CBOR. A tag before it gives it another meaning, and none is read.
pub(crate) const fn tag() -> Message<'static> {
    Message::plain("cbor.tag", "an item is tagged")
}

/// An item is one value of CBOR.
pub(crate) const fn float() -> Message<'static> {
    Message::plain("cbor.float", "an item is a floating-point number")
}

/// An item is one value of CBOR. A simple value is a kind of one, and `false`, `true` and `null` the ones that are read.
pub(crate) const fn simple() -> Message<'static> {
    Message::plain("cbor.simple", "an item is a simple value other than false, true and null")
}

/// UTF-8 is the name of an encoding of text and stays as it is.
pub(crate) const fn utf8() -> Message<'static> {
    Message::plain("cbor.utf8", "a text is not UTF-8")
}

/// A map is a list of keys with a value each, and either may hold others.
pub(crate) const fn depth() -> Message<'static> {
    Message::plain("cbor.depth", "a map or an array is nested deeper than is read")
}

/// An item is one value of CBOR.
pub(crate) const fn items() -> Message<'static> {
    Message::plain("cbor.items", "the CBOR holds more items than are read")
}

/// A map is a list of keys with a value each, written in order of the keys.
pub(crate) const fn unsorted() -> Message<'static> {
    Message::plain("cbor.unsorted", "a map's key is written before the key it follows")
}

/// A map is a list of keys with a value each.
pub(crate) const fn duplicate_key() -> Message<'static> {
    Message::plain("cbor.duplicate_key", "a map's key is written twice")
}

/// An item is one value of CBOR, and the bytes hold one alone.
pub(crate) const fn trailing() -> Message<'static> {
    Message::plain("cbor.trailing", "something follows the item")
}

/// What is one of the messages above. The number is the most that is read.
pub(crate) fn part_bytes(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} byte")
    } else {
        format!("{what}, which is {most} bytes")
    };
    Message::new("cbor.part.bytes", english)
        .public("what", what.said())
        .public("most", most)
}

/// What is one of the messages above. The number is the most that is read.
pub(crate) fn part_levels(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} level")
    } else {
        format!("{what}, which is {most} levels")
    };
    Message::new("cbor.part.levels", english)
        .public("what", what.said())
        .public("most", most)
}

/// What is one of the messages above. The number is the most that is read.
pub(crate) fn part_items(what: &dyn Says, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = if most.get() == 1 {
        format!("{what}, which is {most} item")
    } else {
        format!("{what}, which is {most} items")
    };
    Message::new("cbor.part.items", english)
        .public("what", what.said())
        .public("most", most)
}

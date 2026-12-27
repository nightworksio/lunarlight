//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// XML is a way to write a document as text with tags, such as `<name>`.
///
/// `xml.kind.syntax`
pub(crate) const fn kind_syntax() -> Message<'static> {
    Message::plain("xml.kind.syntax", "the markup is not written as XML writes it")
}

/// A document type is a part of a file that describes the rest.
///
/// `xml.kind.doctype`
pub(crate) const fn kind_doctype() -> Message<'static> {
    Message::plain("xml.kind.doctype", "a document type is not read")
}

/// An entity is a name that stands for a character, such as &amp;.
///
/// `xml.kind.entity`
pub(crate) const fn kind_entity() -> Message<'static> {
    Message::plain("xml.kind.entity", "an entity is not one of the five XML defines")
}

/// XML is a way to write a document as text with tags, such as `<name>`.
///
/// `xml.kind.character`
pub(crate) const fn kind_character() -> Message<'static> {
    Message::plain("xml.kind.character", "a character is one XML does not allow")
}

/// An attribute is a name and a value in a tag.
///
/// `xml.kind.duplicate_attribute`
pub(crate) const fn kind_duplicate_attribute() -> Message<'static> {
    Message::plain("xml.kind.duplicate_attribute", "an attribute is in its tag twice")
}

/// An element is a tag, what is in it, and the tag that ends it.
///
/// `xml.kind.mismatched`
pub(crate) const fn kind_mismatched() -> Message<'static> {
    Message::plain("xml.kind.mismatched", "an end tag does not close the element that is open")
}

/// An element is a tag, what is in it, and the tag that ends it.
///
/// `xml.kind.unclosed`
pub(crate) const fn kind_unclosed() -> Message<'static> {
    Message::plain("xml.kind.unclosed", "the text ends with an element open")
}

/// An element is a tag, what is in it, and the tag that ends it.
///
/// `xml.kind.no_root`
pub(crate) const fn kind_no_root() -> Message<'static> {
    Message::plain("xml.kind.no_root", "there is no element")
}

/// An element is a tag, what is in it, and the tag that ends it. The root element holds every other.
///
/// `xml.kind.second_root`
pub(crate) const fn kind_second_root() -> Message<'static> {
    Message::plain("xml.kind.second_root", "there is an element after the root element")
}

/// An element is a tag, what is in it, and the tag that ends it. The root element holds every other.
///
/// `xml.kind.outside_root`
pub(crate) const fn kind_outside_root() -> Message<'static> {
    Message::plain("xml.kind.outside_root", "there is text outside the root element")
}

/// An element is a tag, what is in it, and the tag that ends it. One element may be in another.
///
/// `xml.kind.too_deep`
pub(crate) fn kind_too_deep(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("elements are nested deeper than {limit}");
    Message::new("xml.kind.too_deep", english)
        .public("limit", limit)
}

/// An element is a tag, what is in it, and the tag that ends it.
///
/// `xml.kind.too_long`
pub(crate) fn kind_too_long(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        format!("an element holds more than {limit} byte of text")
    } else {
        format!("an element holds more than {limit} bytes of text")
    };
    Message::new("xml.kind.too_long", english)
        .public("limit", limit)
}

/// The character is written as U+ and its number, such as U+0007. The bytes are those of the text, counted from 0.
///
/// `xml.unwritable`
pub(crate) fn unwritable(character: &str, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("{character} at byte {at} is a character XML cannot hold");
    Message::new("xml.unwritable", english)
        .public("character", character)
        .public("at", at)
}

/// XML is a way to write a document as text with tags, such as `<name>`.
///
/// `xml.explained.read.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_what() -> Sentence<'static> {
    Sentence::plain("xml.explained.read.what", "The XML cannot be read.")
}

/// It is said of a file somebody else wrote.
///
/// `xml.explained.read.refused`
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_refused() -> Sentence<'static> {
    Sentence::plain("xml.explained.read.refused", "The file asks for something that is never done for a file from elsewhere, so nothing in it was read.")
}

/// A document type is a part of a file that describes the rest, and entities are names it gives to texts.
///
/// `xml.explained.read.doctype`
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_doctype() -> Sentence<'static> {
    Sentence::plain("xml.explained.read.doctype", "Remove the document type from the file, and write out what its entities stand for.")
}

/// An entity is a name that stands for a character. The number is written so in the file and stays as it is.
///
/// `xml.explained.read.entity`
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_entity() -> Sentence<'static> {
    Sentence::plain("xml.explained.read.entity", "Write the character itself, or as a number such as &#160;, in place of the entity.")
}

/// XML is a way to write a document as text with tags, such as `<name>`.
///
/// `xml.explained.write.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_write_what() -> Sentence<'static> {
    Sentence::plain("xml.explained.write.what", "The text cannot be written as XML.")
}

/// A control character is one that is not shown.
///
/// `xml.explained.write.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_write_means() -> Sentence<'static> {
    Sentence::plain("xml.explained.write.means", "It holds a control character that XML cannot hold in any spelling, so nothing was written.")
}

/// The character is a control character, one that is not shown.
///
/// `xml.explained.write.todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_write_todo() -> Sentence<'static> {
    Sentence::plain("xml.explained.write.todo", "Remove or replace the character before the text is written.")
}

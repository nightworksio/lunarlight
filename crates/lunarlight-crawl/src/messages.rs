//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry.
///
/// `crawl.kind.too_large`
pub(crate) const fn kind_too_large() -> Message<'static> {
    Message::plain("crawl.kind.too_large", "the sitemap is larger than is read")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. UTF-8 is the name of an encoding.
///
/// `crawl.kind.encoding`
pub(crate) const fn kind_encoding() -> Message<'static> {
    Message::plain("crawl.kind.encoding", "the sitemap is not UTF-8")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. It is written in XML.
///
/// `crawl.kind.xml`
pub(crate) const fn kind_xml() -> Message<'static> {
    Message::plain("crawl.kind.xml", "the sitemap is not XML that is read")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. An element of XML may hold other elements.
///
/// `crawl.kind.too_deep`
pub(crate) const fn kind_too_deep() -> Message<'static> {
    Message::plain("crawl.kind.too_deep", "the sitemap nests deeper than is read")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. A sitemap index lists other sitemaps.
///
/// `crawl.kind.not_a_sitemap`
pub(crate) const fn kind_not_a_sitemap() -> Message<'static> {
    Message::plain("crawl.kind.not_a_sitemap", "the document is no sitemap or sitemap index")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry.
///
/// `crawl.kind.too_many`
pub(crate) const fn kind_too_many() -> Message<'static> {
    Message::plain("crawl.kind.too_many", "the sitemap holds more entries than are read")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. The entry is a number, counted from 0.
///
/// `crawl.write.unwritable`
pub(crate) fn write_unwritable(entry: impl Into<Whole>) -> Message<'static> {
    let entry: Whole = entry.into();
    let english = format!("entry {entry} holds a character XML cannot hold");
    Message::new("crawl.write.unwritable", english)
        .public("entry", entry)
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry.
///
/// `crawl.write.too_many`
pub(crate) fn write_too_many(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("a sitemap holds at most {limit} entries");
    Message::new("crawl.write.too_many", english)
        .public("limit", limit)
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry.
///
/// `crawl.write.too_large`
pub(crate) fn write_too_large(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("a sitemap is at most {limit} bytes");
    Message::new("crawl.write.too_large", english)
        .public("limit", limit)
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry.
///
/// `crawl.explained.what.not_a_sitemap`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_not_a_sitemap() -> Sentence<'static> {
    Sentence::plain("crawl.explained.what.not_a_sitemap", "The address does not answer with a sitemap.")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry.
///
/// `crawl.explained.what.unread`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_unread() -> Sentence<'static> {
    Sentence::plain("crawl.explained.what.unread", "The sitemap cannot be read.")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry.
///
/// `crawl.explained.what.unwritable`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_unwritable() -> Sentence<'static> {
    Sentence::plain("crawl.explained.what.unwritable", "An entry of the sitemap cannot be written in XML.")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. The protocol says how large one may be.
///
/// `crawl.explained.what.larger`
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_larger() -> Sentence<'static> {
    Sentence::plain("crawl.explained.what.larger", "The sitemap is larger than one sitemap may be.")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry.
///
/// `crawl.explained.means.unwritten`
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_unwritten() -> Sentence<'static> {
    Sentence::plain("crawl.explained.means.unwritten", "No sitemap was written.")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry.
///
/// `crawl.explained.todo.not_a_sitemap`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_not_a_sitemap() -> Sentence<'static> {
    Sentence::plain("crawl.explained.todo.not_a_sitemap", "Check that the address is the sitemap's, and not a page of its site.")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. UTF-8 is the name of an encoding.
///
/// `crawl.explained.todo.encoding`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_encoding() -> Sentence<'static> {
    Sentence::plain("crawl.explained.todo.encoding", "Ask the site's owner to write it in UTF-8, as the sitemap protocol asks.")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. The limit is one of the application.
///
/// `crawl.explained.todo.larger`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_larger() -> Sentence<'static> {
    Sentence::plain("crawl.explained.todo.larger", "Check that the address is the sitemap you meant, or raise the limit if it is.")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. A control character is one that is not shown.
///
/// `crawl.explained.todo.unwritable`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unwritable() -> Sentence<'static> {
    Sentence::plain("crawl.explained.todo.unwritable", "Take the control character out of the entry's address or dates.")
}

/// A sitemap is a file in which a site lists the addresses of its pages, each an entry. A sitemap index lists other sitemaps.
///
/// `crawl.explained.todo.split`
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_split() -> Sentence<'static> {
    Sentence::plain("crawl.explained.todo.split", "Split the entries over several sitemaps, and list those in a sitemap index.")
}

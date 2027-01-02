//! What the CAMT reader asks of the document's XML.
//!
//! A statement is untrusted, and XML has two ways to make a small file
//! large or to make a parser fetch something: a document type that
//! declares entities, and references to them. `lunarlight-xml` reads
//! neither. A document type is refused where it stands, and a reference
//! resolves only when it is one of the five XML itself defines or a
//! character by its number, so nothing a document declares is ever
//! expanded.
//!
//! The document is read an event at a time. Only one element is ever held
//! as a tree: an entry, a balance or the account, each of which is small
//! and bounded by the limits.

use lunarlight_xml::{Element, Kind, Node, Options, Reader};

use crate::error::Error;
use crate::limit::Limits;
use crate::text::{line_of, stated};

/// A reader at the start of `text`, nesting no deeper than the limit
/// allows. White space before the declaration and `--` in a comment are
/// read past, as a statement is written by any bank's own software.
pub(crate) fn reader<'t>(text: &'t str, limits: &Limits) -> Reader<'t> {
    Reader::new(text, Options::new(limits.most_depth()).lenient())
}

/// The error a document is refused with, in the words of this crate.
///
/// A document with no element at all is no message of any kind, which is
/// what a file with only a declaration in it is.
pub(crate) fn refused(error: lunarlight_xml::Error) -> Error {
    let line = error.line();
    match error.reason() {
        Kind::Doctype => Error::Dtd { line },
        Kind::Entity => Error::Entity { line },
        Kind::TooDeep { most: limit } => Error::TooDeep { most: limit },
        Kind::NoRoot => Error::NotThisFormat,
        // Every other way XML is broken, whatever the reader names it, is a
        // document that is not well-formed.
        _ => Error::Malformed { line },
    }
}

/// Refuses `element` when it, or an element within it, holds more text
/// directly than the field limit.
///
/// The limit is on what one element of a tree holds. The elements that
/// are read as a stream, the document and a statement among them, hold
/// little but the space between their children, and a statement with
/// thousands of entries holds a lot of that.
pub(crate) fn held(element: &Element<'_>, text: &str, limit: usize) -> Result<(), Error> {
    let mut walking = vec![element];
    while let Some(element) = walking.pop() {
        let mut held = 0usize;
        for node in element.content() {
            match node {
                Node::Element(child) => walking.push(child),
                Node::Text(said) | Node::CData(said) => {
                    held = held.saturating_add(said.as_str().len());
                    if held > limit {
                        let line = line_of(text, said.outer().start);
                        return Err(Error::FieldTooLong { line, most: limit });
                    }
                }
                Node::Comment(_) | Node::Instruction(_) | Node::Doctype(_) => {}
            }
        }
    }
    Ok(())
}

/// What the reader asks of an element beyond what `lunarlight-xml` answers.
pub(crate) trait Stated {
    /// The text of the element `path` leads to, or `None` when there is no
    /// such element or it holds nothing but whitespace.
    fn stated(&self, path: &[&str]) -> Option<String>;

    /// The currency an amount element names in its `Ccy` attribute,
    /// whatever its prefix.
    fn currency(&self) -> Option<&str>;
}

impl Stated for Element<'_> {
    fn stated(&self, path: &[&str]) -> Option<String> {
        stated(&self.path(path)?.own_text())
    }

    fn currency(&self) -> Option<&str> {
        let named = self
            .attributes()
            .iter()
            .find(|attribute| attribute.local() == "Ccy");
        named.map(lunarlight_xml::Attribute::value)
    }
}

#[cfg(test)]
mod tests;

//! A whole document read into a tree.

use crate::error::{Error, Kind};
use crate::node::{Element, Node};
use crate::options::Options;
use crate::reader::{Event, Reader};

/// A document: its root element, and what stands before and after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document<'t> {
    root: Element<'t>,
    before: Vec<Node<'t>>,
    after: Vec<Node<'t>>,
}

impl<'t> Document<'t> {
    /// The root element.
    #[must_use]
    pub const fn root(&self) -> &Element<'t> {
        &self.root
    }

    /// The root element, without the rest.
    #[must_use]
    pub fn into_root(self) -> Element<'t> {
        self.root
    }

    /// What stands before the root element: the declaration, comments,
    /// instructions, space, and a document type where one is passed over.
    #[must_use]
    pub fn before(&self) -> &[Node<'t>] {
        &self.before
    }

    /// What stands after the root element: comments, instructions and
    /// space.
    #[must_use]
    pub fn after(&self) -> &[Node<'t>] {
        &self.after
    }
}

/// Reads all of `text` into a tree.
///
/// In HTML, the document is held to one element at its top, as XML is,
/// and text may stand around it. A document whose `html` element is left
/// out, or a part of a template with several elements at its top, is read
/// with a [`Reader`] instead.
///
/// # Errors
///
/// The first thing in the document that is not XML, or that XML allows
/// and `options` do not. In HTML, [`Kind::NoRoot`] and [`Kind::SecondRoot`]
/// where the document has no element or more than one at its top.
pub fn parse(text: &str, options: Options) -> Result<Document<'_>, Error> {
    let mut reader = Reader::new(text, options);
    let mut before = Vec::new();
    let root = loop {
        match reader.read()? {
            Event::Start(root) => break reader.complete(root)?,
            // XML's reader refuses a document with no element before it
            // ends; HTML's gives the end.
            Event::Eof => return Err(Error::new(Kind::NoRoot, text, text.len())),
            other => before.extend(other.node()),
        }
    };
    let mut after = Vec::new();
    loop {
        match reader.read()? {
            Event::Eof => break,
            Event::Start(second) => {
                return Err(Error::new(Kind::SecondRoot, text, second.start.start));
            }
            other => after.extend(other.node()),
        }
    }
    Ok(Document {
        root,
        before,
        after,
    })
}

#[cfg(test)]
mod tests;

//! A whole document read into a tree.

use std::fmt;

use crate::error::{Error, Kind};
use crate::node::{Element, Node};
use crate::options::Options;
use crate::reader::{Event, Reader};

/// A document: its root element, and what stands before and after it.
#[derive(Clone, PartialEq, Eq)]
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

impl fmt::Debug for Document<'_> {
    /// Its root element as that prints, and how many parts stand before
    /// and after it, and not what any of them says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document")
            .field("root", &self.root)
            .field("before", &self.before.len())
            .field("after", &self.after.len())
            .finish()
    }
}

/// Reads all of `text` into a tree.
///
/// In HTML, the document is held to one element at its top, as XML is,
/// and text may stand around it. A document whose `html` element is left
/// out, or a part of a template with several elements at its top, is read
/// with a [`Reader`] instead.
///
/// The tree is held whole, and is far larger than its text: an empty
/// element of four bytes is a node of up to 128 bytes on a 64-bit target,
/// so a tree is up to 32 times its text, and twice that while a vector of
/// nodes grows. [`Options::nodes`] bounds how many a document holds.
///
/// # Errors
///
/// The first thing in the document that is not XML, or that XML allows
/// and `options` do not. In HTML, [`Kind::NoRoot`] and [`Kind::SecondRoot`]
/// where the document has no element or more than one at its top.
/// [`Kind::TooMany`] where it holds more nodes than `options` allow.
pub fn parse(text: &str, options: Options) -> Result<Document<'_>, Error> {
    let mut reader = Reader::new(text, options);
    let mut before = Vec::new();
    let root = reader.read_to_root(|other| before.extend(other.node()))?;
    let root = reader.complete(root)?;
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

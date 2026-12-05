//! A whole document read into a tree.

use crate::error::Error;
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
/// # Errors
///
/// The first thing in the document that is not XML, or that XML allows
/// and `options` do not.
pub fn parse(text: &str, options: Options) -> Result<Document<'_>, Error> {
    let mut reader = Reader::new(text, options);
    let mut before = Vec::new();
    let root = loop {
        match reader.read()? {
            Event::Start(root) => break reader.complete(root)?,
            other => before.extend(other.node()),
        }
    };
    let mut after = Vec::new();
    loop {
        match reader.read()? {
            Event::Eof => break,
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

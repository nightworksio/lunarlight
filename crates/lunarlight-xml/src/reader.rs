//! A document read an event at a time, and one element of it as a tree.
//!
//! A large document need never be held as a tree: a caller reads events up
//! to the element it wants, and has only that one read into an
//! [`Element`]. Each event knows where in the text it is.

mod xml;

use std::mem;
use std::ops::Range;

use crate::error::Error;
use crate::node::{Element, Markup, Node, Text};
use crate::options::Options;

/// One step through a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event<'t> {
    /// An element opened. It has its name, its attributes and its start tag,
    /// and nothing in it yet. An element written `<a/>` is followed by its
    /// [`End`](Self::End) like any other, so that every element ends one
    /// way.
    Start(Element<'t>),
    /// The innermost open element closed, at its end tag. For one written
    /// `<a/>`, the place is empty, at the end of its tag.
    End(Range<usize>),
    /// Text: in an element, or space outside the root element.
    Text(Text<'t>),
    /// A CDATA section.
    CData(Text<'t>),
    /// A comment.
    Comment(Markup<'t>),
    /// A processing instruction, or the XML declaration.
    Instruction(Markup<'t>),
    /// A document type that only names its definition, where
    /// [`Doctype::Named`](crate::Doctype::Named) passes it.
    Doctype(Markup<'t>),
    /// The document ended, with its root element read and closed. Reading
    /// on gives this again.
    Eof,
}

impl<'t> Event<'t> {
    /// The node this event is, when it is one by itself.
    pub(crate) fn node(self) -> Option<Node<'t>> {
        match self {
            Self::Text(text) => Some(Node::Text(text)),
            Self::CData(text) => Some(Node::CData(text)),
            Self::Comment(markup) => Some(Node::Comment(markup)),
            Self::Instruction(markup) => Some(Node::Instruction(markup)),
            Self::Doctype(markup) => Some(Node::Doctype(markup)),
            Self::Start(_) | Self::End(_) | Self::Eof => None,
        }
    }
}

/// A document being read.
///
/// The text is a `str`, so it is UTF-8 whatever its declaration says. A
/// byte order mark at its start is passed over, and every place an event
/// gives counts from the first byte of the text, the mark included.
///
/// Every check is made as the reader comes to it: a document is not known
/// to be whole until [`Event::Eof`]. After an error, reading on gives the
/// same error.
///
/// A character XML does not allow, such as a control character, is refused
/// wherever it is written: in text, a name, an attribute, a comment, a CDATA
/// section or an instruction. It is refused as one written by number is, so
/// a document that writes it either way gets one answer, and before
/// anything else in the tag, text or other part it is in.
#[derive(Debug)]
pub struct Reader<'t> {
    xml: xml::Xml<'t>,
    failed: Option<Error>,
}

impl<'t> Reader<'t> {
    /// A reader at the start of `text`.
    #[must_use]
    pub fn new(text: &'t str, options: Options) -> Self {
        Self {
            xml: xml::Xml::new(text, options),
            failed: None,
        }
    }

    /// How many elements are open.
    #[must_use]
    pub const fn depth(&self) -> usize {
        self.xml.depth()
    }

    /// The next step through the document.
    ///
    /// # Errors
    ///
    /// The first thing in the document that is not XML, or that XML allows
    /// and the options do not. [`Error::kind`] says which.
    pub fn read(&mut self) -> Result<Event<'t>, Error> {
        if let Some(failed) = self.failed {
            return Err(failed);
        }
        let read = self.xml.next();
        if let Err(error) = read {
            self.failed = Some(error);
        }
        read
    }

    /// The rest of the innermost open element, read into `element`: what it
    /// holds and its end tag. Called with the element of the
    /// [`Event::Start`] just read, it gives that element whole, and the next
    /// event is the one after its end.
    ///
    /// The tree is built in a loop of its own rather than by calling itself,
    /// so the depth the options allow is the only limit on it.
    ///
    /// # Errors
    ///
    /// What [`read`](Self::read) refuses on the way.
    pub fn complete(&mut self, element: Element<'t>) -> Result<Element<'t>, Error> {
        let mut above: Vec<Element<'t>> = Vec::new();
        let mut current = element;
        loop {
            let node = match self.read()? {
                Event::Start(child) => {
                    above.push(mem::replace(&mut current, child));
                    continue;
                }
                Event::End(tag) => {
                    if !current.self_closing {
                        current.end = Some(tag);
                    }
                    let Some(parent) = above.pop() else {
                        return Ok(current);
                    };
                    Some(Node::Element(mem::replace(&mut current, parent)))
                }
                // Only where no element was open: the document has ended.
                Event::Eof => return Ok(current),
                other => other.node(),
            };
            current.content.extend(node);
        }
    }
}

#[cfg(test)]
mod tests;

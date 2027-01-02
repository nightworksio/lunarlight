//! A document read an event at a time, and one element of it as a tree.
//!
//! A large document need never be held as a tree: a caller reads events up
//! to the element it wants, and has only that one read into an
//! [`Element`]. Each event knows where in the text it is.

mod xml;

use std::ops::Range;
use std::{fmt, mem};

use crate::error::{Error, Kind};
#[cfg(feature = "html")]
use crate::html::Html;
use crate::node::{Element, Markup, Node, Text};
use crate::options::Options;

/// One step through a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event<'t> {
    /// An element opened. It has its name, its attributes and its start tag,
    /// and nothing in it yet. An element written `<a/>`, and in HTML a void
    /// element, is followed by its [`End`](Self::End) like any other, so
    /// that every element ends one way.
    Start(Element<'t>),
    /// The innermost open element closed, at its end tag. For one written
    /// `<a/>`, or a void one, the place is empty, at the end of its tag.
    /// For an HTML element whose end tag is left out, it is empty where the
    /// end is implied: at the tag or the text that implies it, or at the end
    /// of the document.
    End(Range<usize>),
    /// Text: in an element, or space outside the root element. In HTML,
    /// any text outside an element.
    Text(Text<'t>),
    /// A CDATA section. HTML has one only in SVG and `MathML`.
    CData(Text<'t>),
    /// A comment. In HTML, also what a browser reads as one, such as
    /// `<?php … ?>` up to its first `>`.
    Comment(Markup<'t>),
    /// A processing instruction, or the XML declaration. HTML has none.
    Instruction(Markup<'t>),
    /// A document type that only names its definition, where
    /// [`Doctype::Named`](crate::Doctype::Named) passes it. In HTML, every
    /// document type.
    Doctype(Markup<'t>),
    /// In HTML, a tag that is no part of the elements: an end tag that
    /// closes no open element, `</>`, and a start tag that cannot open where
    /// it stands, such as a second `<body>` or a `<select>` in a `select`.
    /// It is not a part of any element, and a tree read with
    /// [`Reader::complete`] leaves it out; its bytes stay within the range
    /// of the element it stands in.
    Stray(Range<usize>),
    /// The document ended, with its root element read and closed, and in
    /// HTML every element closed. Reading on gives this again.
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
            Self::Start(_) | Self::End(_) | Self::Stray(_) | Self::Eof => None,
        }
    }

    /// Where the node this event gives starts, when it gives one: what
    /// [`Options::nodes`] counts. An end and a stray tag are no node.
    const fn node_at(&self) -> Option<usize> {
        match self {
            Self::Start(element) => Some(element.start.start),
            Self::Text(text) | Self::CData(text) => Some(text.outer.start),
            Self::Comment(markup) | Self::Instruction(markup) | Self::Doctype(markup) => {
                Some(markup.outer.start)
            }
            Self::End(_) | Self::Stray(_) | Self::Eof => None,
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
///
/// # HTML
///
/// With the `html` feature and `Options::html`, the text is read as
/// WHATWG's tokenizer reads
/// HTML, and every byte of it, the byte order mark aside, is in exactly one
/// event, in order. Each element ends where HTML ends it: a void element at
/// its tag, and an element whose end tag is left out, such as a `p`, an
/// `li` or a `td`, where the next tag or the end of the document implies
/// its end. Text in `script`, `style`, `textarea` and `title` is one run up
/// to the end tag. Nothing in HTML is refused but a tag the text ends in,
/// which a browser drops, and the limits of the options. A document may
/// hold any number of elements at its top, and text between them.
///
/// The events are HTML's tokens with the ends HTML implies, not the tree a
/// browser builds. Where a browser would move a part or make one up, the
/// events follow the text instead:
///
/// - no element is made up: an `html`, `head`, `body` or `tbody` left out
///   of the text has no event, and nor does a formatting element a browser
///   opens again, such as the `b` it puts in the second `p` of
///   `<p><b>x<p>y`;
/// - nothing is moved: text or an element written directly in a `table`
///   stays where it is written, where a browser moves it before the table;
/// - formatting elements closed out of order, as in `<b><i></b></i>`, close
///   as their end tags come: the `i` ends at `</b>`, and `</i>` is a
///   [`Event::Stray`]. A browser's adoption agency would reopen the `i`;
/// - a table part outside a table, as a template that is included into a
///   table holds, is an element, where a browser passes its tag over;
/// - `</p>` with no `p` open and `</br>` are [`Event::Stray`], where a
///   browser makes them a `p` and a `br`;
/// - a line feed straight after `<pre>`, `<listing>` or `<textarea>` stays
///   in the text, where a browser leaves it out.
pub struct Reader<'t> {
    text: &'t str,
    steps: Steps<'t>,
    failed: Option<Error>,
    /// How many nodes have been given.
    nodes: usize,
    /// The most nodes the options allow.
    most: usize,
}

/// What reads the steps: XML's or HTML's.
enum Steps<'t> {
    Xml(Box<xml::Xml<'t>>),
    #[cfg(feature = "html")]
    Html(Box<Html<'t>>),
}

impl fmt::Debug for Reader<'_> {
    /// How many elements are open and the error it stopped at, and not the
    /// text it reads.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reader")
            .field("depth", &self.depth())
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}

impl<'t> Reader<'t> {
    /// A reader at the start of `text`.
    #[must_use]
    pub fn new(text: &'t str, options: Options) -> Self {
        #[cfg(feature = "html")]
        if options.html {
            return Self {
                text,
                steps: Steps::Html(Box::new(Html::new(text, options))),
                failed: None,
                nodes: 0,
                most: options.nodes,
            };
        }
        Self {
            text,
            steps: Steps::Xml(Box::new(xml::Xml::new(text, options))),
            failed: None,
            nodes: 0,
            most: options.nodes,
        }
    }

    /// How many elements are open.
    #[must_use]
    pub fn depth(&self) -> usize {
        match &self.steps {
            Steps::Xml(xml) => xml.depth(),
            #[cfg(feature = "html")]
            Steps::Html(html) => html.depth(),
        }
    }

    /// The next step through the document.
    ///
    /// # Errors
    ///
    /// The first thing in the document that is not XML, or that XML allows
    /// and the options do not. [`Error::reason`] says which. In HTML, a tag
    /// the text ends in, and what passes the options' limits. In either,
    /// [`Kind::TooMany`] at the start of the first node past
    /// [`Options::nodes`].
    pub fn read(&mut self) -> Result<Event<'t>, Error> {
        if let Some(failed) = self.failed {
            return Err(failed);
        }
        let read = match &mut self.steps {
            Steps::Xml(xml) => xml.next(),
            #[cfg(feature = "html")]
            Steps::Html(html) => html.next(),
        };
        let read = read.and_then(|event| self.count(event));
        if let Err(error) = read {
            self.failed = Some(error);
        }
        read
    }

    /// Counts the node `event` gives, if it gives one, and refuses the
    /// first past the options' bound, where it starts. It is counted here,
    /// over both XML's steps and HTML's, so the two are held alike.
    fn count(&mut self, event: Event<'t>) -> Result<Event<'t>, Error> {
        if let Some(at) = event.node_at() {
            if self.nodes >= self.most {
                let limit = self.most;
                return Err(Error::new(Kind::TooMany { most: limit }, self.text, at));
            }
            self.nodes = self.nodes.saturating_add(1);
        }
        Ok(event)
    }

    /// The start of the document's root element, its first: each event
    /// before it is handed to `before`, as a document keeps what stands
    /// before its root or a reader that wants the root alone passes it
    /// over.
    ///
    /// # Errors
    ///
    /// What [`read`](Self::read) refuses on the way, and [`Kind::NoRoot`]
    /// at the end of the text where it ends before any element. XML's
    /// reader refuses such a text itself, and HTML's reads its end, so the
    /// end is refused here, in one place, whichever reads it.
    pub fn read_to_root(
        &mut self,
        mut before: impl FnMut(Event<'t>),
    ) -> Result<Element<'t>, Error> {
        loop {
            match self.read()? {
                Event::Start(root) => return Ok(root),
                Event::Eof => return Err(Error::new(Kind::NoRoot, self.text, self.text.len())),
                other => before(other),
            }
        }
    }

    /// Passes over what is open until `depth` elements are, each to its end
    /// tag, however deep it nests, and builds nothing of it: what a reader
    /// does with one entry of many that it cannot take, so that the others
    /// are read all the same.
    ///
    /// It goes on from a refusal of [`Kind::TooDeep`], which no other step
    /// does, from the element that was refused. What is passed over is held to
    /// everything else: its tags match, and its nodes are counted. Only how
    /// deep it is costs memory, a few bytes for each element open at once.
    ///
    /// # Errors
    ///
    /// What [`read`](Self::read) refuses on the way but for its depth, and a
    /// refusal the reader stopped at that is not of its depth. In HTML, one
    /// of its depth too, as `Options::flat` is how HTML is read past it.
    pub fn pass_over(&mut self, depth: usize) -> Result<(), Error> {
        // The element that was refused is not open yet, and is passed over
        // from its start.
        let mut refused = false;
        let unbounded = self.unbounded(true);
        if let Some(failed) = self.failed {
            if !unbounded || !matches!(failed.reason(), Kind::TooDeep { .. }) {
                return Err(failed);
            }
            self.failed = None;
            refused = true;
        }
        let mut passed = Ok(());
        while passed.is_ok() && (refused || self.depth() > depth) {
            refused = false;
            passed = self.read().map(drop);
        }
        self.unbounded(false);
        passed
    }

    /// Has XML read however deep it nests, or not: whether it is XML, which
    /// alone reads on after a refusal of its depth.
    fn unbounded(&mut self, unbounded: bool) -> bool {
        match &mut self.steps {
            Steps::Xml(xml) => {
                xml.unbounded(unbounded);
                true
            }
            #[cfg(feature = "html")]
            Steps::Html(_) => false,
        }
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
                    if !current.self_closing && !current.void {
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

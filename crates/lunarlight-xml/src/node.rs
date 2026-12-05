//! An element and what it holds, each with the bytes of the text it is
//! written in.
//!
//! Every part knows where it starts and ends, so a caller can change one
//! part by replacing its bytes and leave every other byte as it was. That is
//! how a file someone keeps by hand is edited without reformatting it.

use std::borrow::Cow;
use std::ops::Range;

use crate::decode::{Chars, Mode};
use crate::name::split;

/// The quote an attribute's value is written between.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quote {
    /// `"`.
    Double,
    /// `'`.
    Single,
}

impl Quote {
    /// The quote itself.
    #[must_use]
    pub const fn char(self) -> char {
        match self {
            Self::Double => '"',
            Self::Single => '\'',
        }
    }
}

/// One element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element<'t> {
    pub(crate) name: &'t str,
    pub(crate) start: Range<usize>,
    pub(crate) end: Option<Range<usize>>,
    pub(crate) self_closing: bool,
    pub(crate) attributes: Vec<Attribute<'t>>,
    pub(crate) content: Vec<Node<'t>>,
}

impl<'t> Element<'t> {
    /// Its name, with its prefix: `ns2:Amt`.
    #[must_use]
    pub const fn name(&self) -> &'t str {
        self.name
    }

    /// Its name without its prefix: `Amt`. Formats that are read by name
    /// alone, whatever prefix a writer chose, ask for this.
    #[must_use]
    pub fn local(&self) -> &'t str {
        split(self.name).1
    }

    /// Its prefix: `ns2`, or `None`.
    #[must_use]
    pub fn prefix(&self) -> Option<&'t str> {
        split(self.name).0
    }

    /// Where its name is in its start tag.
    #[must_use]
    pub const fn name_span(&self) -> Range<usize> {
        self.start.start + 1..self.start.start + 1 + self.name.len()
    }

    /// Its start tag, from `<` to `>`: all of it when it is written
    /// `<a/>`.
    #[must_use]
    pub fn start_tag(&self) -> Range<usize> {
        self.start.clone()
    }

    /// Its end tag. `None` when it is written `<a/>`, and in an element a
    /// [`Reader`](crate::Reader) has opened and not yet read to its end.
    #[must_use]
    pub fn end_tag(&self) -> Option<Range<usize>> {
        self.end.clone()
    }

    /// Whether it is written `<a/>`. Content put into one has to rewrite its
    /// tag: there is nowhere between its tags to put it.
    #[must_use]
    pub const fn is_self_closing(&self) -> bool {
        self.self_closing
    }

    /// From the start of its start tag to the end of its end tag.
    #[must_use]
    pub fn outer(&self) -> Range<usize> {
        let end = self.end.as_ref().map_or(self.start.end, |end| end.end);
        self.start.start..end
    }

    /// What is between its tags. An element written `<a/>` has nothing
    /// there, at the end of its tag.
    #[must_use]
    pub fn inner(&self) -> Range<usize> {
        let end = self.end.as_ref().map_or(self.start.end, |end| end.start);
        self.start.end..end
    }

    /// Its attributes, in the order they are written.
    #[must_use]
    pub fn attributes(&self) -> &[Attribute<'t>] {
        &self.attributes
    }

    /// The attribute called `name`, prefix included.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&Attribute<'t>> {
        self.attributes
            .iter()
            .find(|attribute| attribute.name == name)
    }

    /// What the attribute called `name` says.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&str> {
        Some(self.attribute(name)?.value())
    }

    /// What it holds, in order.
    #[must_use]
    pub fn content(&self) -> &[Node<'t>] {
        &self.content
    }

    /// The elements it holds, in order.
    pub fn children(&self) -> impl Iterator<Item = &Self> {
        self.content.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            _ => None,
        })
    }

    /// The elements it holds whose name without its prefix is `local`, in
    /// order.
    pub fn children_named<'a>(&'a self, local: &'a str) -> impl Iterator<Item = &'a Self> {
        self.children().filter(move |child| child.local() == local)
    }

    /// Its first element whose name without its prefix is `local`.
    #[must_use]
    pub fn child(&self, local: &str) -> Option<&Self> {
        self.children().find(|child| child.local() == local)
    }

    /// The element `path` leads to, taking the first child of each name.
    /// An empty path leads to this one.
    #[must_use]
    pub fn path(&self, path: &[&str]) -> Option<&Self> {
        path.iter()
            .try_fold(self, |element, local| element.child(local))
    }

    /// The text it holds directly, with its CDATA, and without the text of
    /// the elements in it.
    #[must_use]
    pub fn own_text(&self) -> String {
        let mut said = String::new();
        for node in &self.content {
            if let Node::Text(text) | Node::CData(text) = node {
                said.push_str(text.as_str());
            }
        }
        said
    }

    /// All the text within it, the text of the elements in it included, in
    /// order. The walk keeps its own list rather than calling itself, so it
    /// needs no more stack for a deep element than for a shallow one.
    #[must_use]
    pub fn text(&self) -> String {
        let mut said = String::new();
        let mut walking = vec![self.content.iter()];
        while let Some(nodes) = walking.last_mut() {
            let Some(node) = nodes.next() else {
                walking.pop();
                continue;
            };
            match node {
                Node::Element(element) => walking.push(element.content.iter()),
                Node::Text(text) | Node::CData(text) => said.push_str(text.as_str()),
                Node::Comment(_) | Node::Instruction(_) | Node::Doctype(_) => {}
            }
        }
        said
    }
}

/// One attribute of a start tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute<'t> {
    pub(crate) name: &'t str,
    pub(crate) at: usize,
    pub(crate) value: Range<usize>,
    pub(crate) quote: Quote,
    pub(crate) said: Cow<'t, str>,
}

impl<'t> Attribute<'t> {
    /// Its name, with its prefix.
    #[must_use]
    pub const fn name(&self) -> &'t str {
        self.name
    }

    /// Its name without its prefix.
    #[must_use]
    pub fn local(&self) -> &'t str {
        split(self.name).1
    }

    /// Its prefix, or `None`.
    #[must_use]
    pub fn prefix(&self) -> Option<&'t str> {
        split(self.name).0
    }

    /// Where its name is.
    #[must_use]
    pub const fn name_span(&self) -> Range<usize> {
        self.at..self.at + self.name.len()
    }

    /// Where its value is, within its quotes. A new value goes here, escaped
    /// for [`quote`](Self::quote).
    #[must_use]
    pub fn value_span(&self) -> Range<usize> {
        self.value.clone()
    }

    /// From its name to its closing quote: what to take out to remove it.
    #[must_use]
    pub const fn outer(&self) -> Range<usize> {
        self.at..self.value.end + 1
    }

    /// The quote its value is written between.
    #[must_use]
    pub const fn quote(&self) -> Quote {
        self.quote
    }

    /// What its value says: references read, and each space, tab and line
    /// end written as it is read as a space.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.said
    }
}

/// Text or the inside of a CDATA section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text<'t> {
    pub(crate) outer: Range<usize>,
    pub(crate) at: usize,
    pub(crate) raw: &'t str,
    pub(crate) said: Cow<'t, str>,
    pub(crate) mode: Mode,
}

impl<'t> Text<'t> {
    /// Where it is: a CDATA section with its `<![CDATA[` and `]]>`.
    #[must_use]
    pub fn outer(&self) -> Range<usize> {
        self.outer.clone()
    }

    /// Where what it says is written: the inside of a CDATA section, and all
    /// of a text.
    #[must_use]
    pub const fn inner(&self) -> Range<usize> {
        self.at..self.at + self.raw.len()
    }

    /// What is written at [`inner`](Self::inner), as it is written.
    #[must_use]
    pub const fn raw(&self) -> &'t str {
        self.raw
    }

    /// What it says: references read, and each line's end made `\n`, as XML
    /// reads them.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.said
    }

    /// Each character it says, with the bytes that say it: `&amp;` is one
    /// `&` of five bytes, and `\r\n` one `\n` of two. A change to a few
    /// characters can then replace just their bytes.
    #[must_use]
    pub fn chars(&self) -> Chars<'t> {
        Chars::new(self.raw, self.at, self.mode)
    }
}

/// A comment, an instruction, the XML declaration or a document type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markup<'t> {
    pub(crate) outer: Range<usize>,
    pub(crate) at: usize,
    pub(crate) raw: &'t str,
}

impl<'t> Markup<'t> {
    /// Where it is, from `<` to `>`.
    #[must_use]
    pub fn outer(&self) -> Range<usize> {
        self.outer.clone()
    }

    /// Where what it holds is: inside `<!--` and `-->`, `<?` and `?>`, or
    /// after `<!DOCTYPE` and its space.
    #[must_use]
    pub const fn inner(&self) -> Range<usize> {
        self.at..self.at + self.raw.len()
    }

    /// What it holds, as it is written. Nothing in it is read.
    #[must_use]
    pub const fn as_str(&self) -> &'t str {
        self.raw
    }
}

/// A part of what an element or a document holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node<'t> {
    /// An element.
    Element(Element<'t>),
    /// Text, as one run up to the next markup, its references included.
    Text(Text<'t>),
    /// A CDATA section.
    CData(Text<'t>),
    /// A comment.
    Comment(Markup<'t>),
    /// A processing instruction, or the XML declaration.
    Instruction(Markup<'t>),
    /// A document type that names its definition, where
    /// [`Doctype::Named`](crate::Doctype::Named) passes it.
    Doctype(Markup<'t>),
}

impl Node<'_> {
    /// Where it is, from its first byte to its last.
    #[must_use]
    pub fn outer(&self) -> Range<usize> {
        match self {
            Self::Element(element) => element.outer(),
            Self::Text(text) | Self::CData(text) => text.outer(),
            Self::Comment(markup) | Self::Instruction(markup) | Self::Doctype(markup) => {
                markup.outer()
            }
        }
    }
}

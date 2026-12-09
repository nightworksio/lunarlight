//! An element and what it holds, each with the bytes of the text it is
//! written in.
//!
//! Every part knows where it starts and ends, so a caller can change one
//! part by replacing its bytes and leave every other byte as it was. That is
//! how a file someone keeps by hand is edited without reformatting it.
//!
//! An element of HTML is the same kind of thing as one of XML, with what
//! HTML adds: it may be void, its end tag may be left out, an attribute may
//! be written without quotes or without a value, and names are compared
//! without regard to ASCII case.

use std::borrow::Cow;
use std::fmt;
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

/// How an attribute's value is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Written {
    /// Between quotes, as XML always writes it.
    Quoted(Quote),
    /// Without quotes, as HTML allows: `width=600`. A new value with a
    /// space, a quote, `=`, `<`, `>` or a backtick in it needs quotes
    /// written around it.
    Unquoted,
    /// Not at all, as HTML allows: `<input disabled>`. A value is added by
    /// writing `="…"` after the name.
    NameOnly,
}

/// Whether `name` is `wanted`: exactly in XML, and in HTML whatever the
/// ASCII case of either.
fn same(name: &str, wanted: &str, html: bool) -> bool {
    if html {
        name.eq_ignore_ascii_case(wanted)
    } else {
        name == wanted
    }
}

/// The prefix of a name and what follows it. An HTML name has no prefix: a
/// colon in it is a part of it, as in Outlook's `<o:p>`.
fn parts(name: &str, html: bool) -> (Option<&str>, &str) {
    if html { (None, name) } else { split(name) }
}

/// One element.
#[derive(Clone, PartialEq, Eq)]
pub struct Element<'t> {
    pub(crate) name: &'t str,
    pub(crate) start: Range<usize>,
    pub(crate) end: Option<Range<usize>>,
    pub(crate) self_closing: bool,
    pub(crate) void: bool,
    pub(crate) html: bool,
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
    /// alone, whatever prefix a writer chose, ask for this. In HTML, its
    /// whole name.
    #[must_use]
    pub fn local(&self) -> &'t str {
        parts(self.name, self.html).1
    }

    /// Its prefix: `ns2`, or `None`. In HTML, always `None`.
    #[must_use]
    pub fn prefix(&self) -> Option<&'t str> {
        parts(self.name, self.html).0
    }

    /// Whether it was read as HTML, where names are compared without regard
    /// to ASCII case.
    #[must_use]
    pub const fn is_html(&self) -> bool {
        self.html
    }

    /// Where its name is in its start tag.
    #[must_use]
    pub const fn name_span(&self) -> Range<usize> {
        self.start.start.saturating_add(1)
            ..self
                .start
                .start
                .saturating_add(1)
                .saturating_add(self.name.len())
    }

    /// Its start tag, from `<` to `>`: all of it when it is written
    /// `<a/>`.
    #[must_use]
    pub fn start_tag(&self) -> Range<usize> {
        self.start.clone()
    }

    /// Its end tag. `None` when its start tag closes it, as `<a/>` or a
    /// void element does, and in an element a [`Reader`](crate::Reader) has
    /// opened and not yet read to its end. An HTML element whose end tag is
    /// left out has an empty one, where its end is implied.
    #[must_use]
    pub fn end_tag(&self) -> Option<Range<usize>> {
        self.end.clone()
    }

    /// Whether it is written `<a/>` and closed by that. Content put into one
    /// has to rewrite its tag: there is nowhere between its tags to put it.
    /// In HTML only an element of SVG or `MathML` is closed by its slash: on
    /// any other, a browser passes the slash over, and `<div/>` opens a
    /// `div` like `<div>`.
    #[must_use]
    pub const fn is_self_closing(&self) -> bool {
        self.self_closing
    }

    /// Whether it is one of HTML's void elements, such as `br`, `img` or
    /// `meta`, which have no content and no end tag, written with a slash
    /// or without one.
    #[must_use]
    pub const fn is_void(&self) -> bool {
        self.void
    }

    /// From the start of its start tag to the end of its end tag, or to
    /// where its end is implied.
    #[must_use]
    pub fn outer(&self) -> Range<usize> {
        let end = self.end.as_ref().map_or(self.start.end, |end| end.end);
        self.start.start..end
    }

    /// What is between its tags. An element written `<a/>`, or a void one,
    /// has nothing there, at the end of its tag.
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

    /// The attribute called `name`, prefix included. In HTML, an attribute
    /// may be written twice, and the first is the one a browser reads.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&Attribute<'t>> {
        self.attributes
            .iter()
            .find(|attribute| same(attribute.name, name, self.html))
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
        self.children().filter(move |child| child.is(local))
    }

    /// Its first element whose name without its prefix is `local`.
    #[must_use]
    pub fn child(&self, local: &str) -> Option<&Self> {
        self.children().find(|child| child.is(local))
    }

    fn is(&self, local: &str) -> bool {
        same(self.local(), local, self.html)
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

impl fmt::Debug for Element<'_> {
    /// Where it is and how many attributes and parts it holds, and not what
    /// they say: an app's settings file holds its key as an element's text.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Element")
            .field("outer", &self.outer())
            .field("attributes", &self.attributes.len())
            .field("content", &self.content.len())
            .finish()
    }
}

/// One attribute of a start tag.
#[derive(Clone, PartialEq, Eq)]
pub struct Attribute<'t> {
    pub(crate) name: &'t str,
    pub(crate) at: usize,
    pub(crate) value: Range<usize>,
    pub(crate) written: Written,
    pub(crate) html: bool,
    pub(crate) said: Cow<'t, str>,
}

impl<'t> Attribute<'t> {
    /// An attribute of an HTML element.
    #[cfg(feature = "html")]
    pub(crate) const fn html(
        name: &'t str,
        at: usize,
        value: Range<usize>,
        written: Written,
        said: Cow<'t, str>,
    ) -> Self {
        Self {
            name,
            at,
            value,
            written,
            html: true,
            said,
        }
    }

    /// Its name, with its prefix.
    #[must_use]
    pub const fn name(&self) -> &'t str {
        self.name
    }

    /// Its name without its prefix. In HTML, its whole name.
    #[must_use]
    pub fn local(&self) -> &'t str {
        parts(self.name, self.html).1
    }

    /// Its prefix, or `None`. In HTML, always `None`.
    #[must_use]
    pub fn prefix(&self) -> Option<&'t str> {
        parts(self.name, self.html).0
    }

    /// Where its name is.
    #[must_use]
    pub const fn name_span(&self) -> Range<usize> {
        self.at..self.at.saturating_add(self.name.len())
    }

    /// Where its value is, within its quotes. A new value goes here, escaped
    /// for [`quote`](Self::quote). For an attribute written with no value,
    /// it is empty, at the end of the name: see [`written`](Self::written).
    #[must_use]
    pub fn value_span(&self) -> Range<usize> {
        self.value.clone()
    }

    /// From its name to the end of its value, its closing quote included:
    /// what to take out to remove it.
    #[must_use]
    pub const fn outer(&self) -> Range<usize> {
        match self.written {
            Written::Quoted(_) => self.at..self.value.end.saturating_add(1),
            Written::Unquoted | Written::NameOnly => self.at..self.value.end,
        }
    }

    /// The quote its value is written between. A value written without
    /// quotes, or not written, has none, and this is then `"`, the quote a
    /// new value is best written between, quotes and all.
    #[must_use]
    pub const fn quote(&self) -> Quote {
        match self.written {
            Written::Quoted(quote) => quote,
            Written::Unquoted | Written::NameOnly => Quote::Double,
        }
    }

    /// How its value is written: between quotes, as XML always has it, or
    /// as HTML also allows, without quotes or without a value.
    #[must_use]
    pub const fn written(&self) -> Written {
        self.written
    }

    /// What its value says: references read, and in XML each space, tab
    /// and line end written as it is read as a space. An HTML attribute
    /// written without a value says nothing.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.said
    }
}

impl fmt::Debug for Attribute<'_> {
    /// Where it is, and not what it says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attribute")
            .field("outer", &self.outer())
            .finish()
    }
}

/// Text or the inside of a CDATA section.
#[derive(Clone, PartialEq, Eq)]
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
        self.at..self.at.saturating_add(self.raw.len())
    }

    /// What is written at [`inner`](Self::inner), as it is written.
    #[must_use]
    pub const fn raw(&self) -> &'t str {
        self.raw
    }

    /// What it says: references read, and each line's end made `\n`, as XML
    /// and HTML read them. The text of an HTML `script` or `style`, and of
    /// the other elements whose text is raw, has no references.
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

impl fmt::Debug for Text<'_> {
    /// Where it is, and not what it says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Text").field("outer", &self.outer).finish()
    }
}

/// A comment, an instruction, the XML declaration or a document type. In
/// HTML, also what a browser reads as a comment: `<?…>`, a `<!…>` that is
/// not a comment, a document type or CDATA, and `</…>` where no name
/// follows `</`.
#[derive(Clone, PartialEq, Eq)]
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
    /// after `<!DOCTYPE` and its space. In HTML, a comment may end with
    /// `--!>` or with the text, and one read from `<?`, `<!` or `</` holds
    /// what follows its `<`, `<!` or `</` up to `>`.
    #[must_use]
    pub const fn inner(&self) -> Range<usize> {
        self.at..self.at.saturating_add(self.raw.len())
    }

    /// What it holds, as it is written. Nothing in it is read.
    #[must_use]
    pub const fn as_str(&self) -> &'t str {
        self.raw
    }
}

impl fmt::Debug for Markup<'_> {
    /// Where it is, and not what it holds: a comment may hold a line
    /// someone took out of use, its key and all.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Markup")
            .field("outer", &self.outer)
            .finish()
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

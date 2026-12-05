//! A document read an event at a time, and one element of it as a tree.
//!
//! A large document need never be held as a tree: a caller reads events up
//! to the element it wants, and has only that one read into an
//! [`Element`]. Each event knows where in the text it is.

use std::mem;
use std::ops::Range;

use quick_xml::errors::{Error as Token, IllFormedError};
use quick_xml::events::Event as Tokens;

use crate::decode::{Mode, decode, is_char, literal};
use crate::error::{Error, Kind};
use crate::name::is_space;
use crate::node::{Element, Markup, Node, Text};
use crate::options::{Doctype, Options};
use crate::tag;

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
    /// [`Doctype::Named`] passes it.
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
    text: &'t str,
    /// The bytes of the byte order mark the tokens do not see.
    skip: usize,
    lexer: quick_xml::Reader<&'t [u8]>,
    options: Options,
    /// The bytes of text each open element holds directly, the innermost
    /// last. Its length is the depth.
    held: Vec<usize>,
    /// Whether the root element has opened.
    rooted: bool,
    /// Whether anything but space, comments and instructions has been read,
    /// after which no document type may come.
    begun: bool,
    /// Where an element written `<a/>` ends, while its end is still to be
    /// given.
    closing: Option<usize>,
    /// Where the first character XML does not allow is written, if one is.
    /// The tokens pass such a character over, so the text is searched for
    /// one once, before any is read.
    unallowed: Option<usize>,
    failed: Option<Error>,
}

impl<'t> Reader<'t> {
    /// A reader at the start of `text`.
    #[must_use]
    pub fn new(text: &'t str, options: Options) -> Self {
        let body = text.strip_prefix('\u{feff}').unwrap_or(text);
        Self {
            text,
            skip: text.len() - body.len(),
            lexer: quick_xml::Reader::from_str(body),
            options,
            held: Vec::new(),
            rooted: false,
            begun: false,
            closing: None,
            unallowed: text
                .char_indices()
                .find(|&(_, char)| !is_char(char))
                .map(|(at, _)| at),
            failed: None,
        }
    }

    /// How many elements are open.
    #[must_use]
    pub const fn depth(&self) -> usize {
        self.held.len()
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
        let mut read = self.step();
        // A step takes the tokens past the whole of the part it reads, or of
        // the part it found wrong. A text run, which they pass only once it
        // is read, is searched as it is read.
        if let Some(unallowed) = self.unallowed(self.position()) {
            read = Err(unallowed);
        }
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

    fn position(&self) -> usize {
        usize::try_from(self.lexer.buffer_position()).map_or(usize::MAX, |at| at + self.skip)
    }

    fn wrong(&self, kind: Kind, at: usize) -> Error {
        Error::new(kind, self.text, at)
    }

    /// The refusal of a character XML does not allow, where one is written
    /// before `end`.
    fn unallowed(&self, end: usize) -> Option<Error> {
        self.unallowed
            .filter(|&at| at < end)
            .map(|at| self.wrong(Kind::Character, at))
    }

    /// The error of the tokens, at the place they give.
    fn token(&self, error: &Token) -> Error {
        let kind = match error {
            Token::IllFormed(
                IllFormedError::MismatchedEndTag { .. } | IllFormedError::UnmatchedEndTag(_),
            ) => Kind::Mismatched,
            _ => Kind::Syntax,
        };
        let at =
            usize::try_from(self.lexer.error_position()).map_or(usize::MAX, |at| at + self.skip);
        self.wrong(kind, at)
    }

    fn step(&mut self) -> Result<Event<'t>, Error> {
        if let Some(at) = self.closing.take() {
            self.held.pop();
            return Ok(Event::End(at..at));
        }
        let before = self.position();
        let token = self
            .lexer
            .read_event()
            .map_err(|error| self.token(&error))?;
        let outer = before..self.position();
        match token {
            Tokens::Start(_) => self.open(outer, false),
            Tokens::Empty(_) => self.open(outer, true),
            Tokens::End(_) => {
                self.held.pop();
                Ok(Event::End(outer))
            }
            Tokens::Text(_) | Tokens::GeneralRef(_) => self.characters(before),
            Tokens::CData(_) => self.cdata(outer),
            Tokens::Comment(_) => Ok(Event::Comment(self.markup(outer, 4, 3))),
            Tokens::PI(_) | Tokens::Decl(_) => Ok(Event::Instruction(self.markup(outer, 2, 2))),
            Tokens::DocType(content) => self.doctype(outer, content.len()),
            Tokens::Eof => self.end(),
        }
    }

    fn open(&mut self, outer: Range<usize>, self_closing: bool) -> Result<Event<'t>, Error> {
        if self.held.is_empty() && self.rooted {
            return Err(self.wrong(Kind::SecondRoot, outer.start));
        }
        if self.held.len() >= self.options.depth {
            let limit = self.options.depth;
            return Err(self.wrong(Kind::TooDeep { limit }, outer.start));
        }
        let end = outer.end;
        let element = tag::start(self.text, outer, self_closing)?;
        self.rooted = true;
        self.begun = true;
        self.held.push(0);
        if self_closing {
            self.closing = Some(end);
        }
        Ok(Event::Start(element))
    }

    /// Adds `bytes` of text to what the innermost open element holds.
    fn hold(&mut self, bytes: usize, at: usize) -> Result<(), Error> {
        let limit = self.options.text;
        if let Some(held) = self.held.last_mut() {
            *held = held.saturating_add(bytes);
            if *held > limit {
                return Err(self.wrong(Kind::TooLong { limit }, at));
            }
        }
        Ok(())
    }

    /// The text that starts at `at`, to the next markup. The tokens give its
    /// references one by one; it is read here as one run, so that what an
    /// element holds is one text between two tags.
    fn characters(&mut self, at: usize) -> Result<Event<'t>, Error> {
        let rest = self.text.get(at..).unwrap_or_default();
        let raw = rest
            .get(..rest.find('<').unwrap_or(rest.len()))
            .unwrap_or_default();
        let end = at + raw.len();
        // The tokens are taken past the run only once it is read, so it is
        // searched here.
        if let Some(unallowed) = self.unallowed(end) {
            return Err(unallowed);
        }
        if self.held.is_empty()
            && let Some(written) = raw.find(|char| !is_space(char))
        {
            return Err(self.wrong(Kind::OutsideRoot, at + written));
        }
        // XML keeps `]]>` out of text, where it would read as the end of a
        // CDATA section that never began.
        if let Some(close) = raw.find("]]>") {
            return Err(self.wrong(Kind::Syntax, at + close));
        }
        let said = decode(self.text, raw, at, Mode::Text)?;
        // The tokens are taken to the end of the run. It was read above, and
        // every reference in it is one of XML's own, so they find nothing
        // wrong in it. They never pass the end of the text, so the walk
        // stops there, or at an error, whatever it is told.
        while self.position() < end && !matches!(self.lexer.read_event(), Ok(Tokens::Eof) | Err(_))
        {
        }
        self.hold(said.len(), at)?;
        Ok(Event::Text(Text {
            outer: at..end,
            at,
            raw,
            said,
            mode: Mode::Text,
        }))
    }

    fn cdata(&mut self, outer: Range<usize>) -> Result<Event<'t>, Error> {
        if self.held.is_empty() {
            return Err(self.wrong(Kind::OutsideRoot, outer.start));
        }
        let at = outer.start + "<![CDATA[".len();
        let raw = self
            .text
            .get(at..outer.end - "]]>".len())
            .unwrap_or_default();
        let said = literal(raw);
        self.hold(said.len(), outer.start)?;
        Ok(Event::CData(Text {
            outer,
            at,
            raw,
            said,
            mode: Mode::Literal,
        }))
    }

    /// A comment, an instruction or a declaration at `outer`, whose opening
    /// and closing are `open` and `close` bytes long.
    fn markup(&self, outer: Range<usize>, open: usize, close: usize) -> Markup<'t> {
        let at = outer.start + open;
        let raw = self.text.get(at..outer.end - close).unwrap_or_default();
        Markup { outer, at, raw }
    }

    /// A document type at `outer`, whose content after `<!DOCTYPE` and its
    /// space is `length` bytes long.
    fn doctype(&mut self, outer: Range<usize>, length: usize) -> Result<Event<'t>, Error> {
        let at = outer.end - 1 - length;
        let raw = self.text.get(at..outer.end - 1).unwrap_or_default();
        let named = self.options.doctype == Doctype::Named && !self.begun && !declares(raw);
        if !named {
            return Err(self.wrong(Kind::Doctype, outer.start));
        }
        self.begun = true;
        Ok(Event::Doctype(Markup { outer, at, raw }))
    }

    fn end(&self) -> Result<Event<'t>, Error> {
        if !self.held.is_empty() {
            return Err(self.wrong(Kind::Unclosed, self.text.len()));
        }
        if !self.rooted {
            return Err(self.wrong(Kind::NoRoot, self.text.len()));
        }
        Ok(Event::Eof)
    }
}

/// Whether the content of a document type declares anything: an internal
/// subset is between `[` and `]`, and every declaration in one starts with
/// `<`. Either counts only outside the quoted literals that name the
/// definition, where XML allows any character but the closing quote, a `[`
/// of an IPv6 address among them. The tokens end a document type only
/// after its last literal closes.
fn declares(raw: &str) -> bool {
    let mut quote = None;
    raw.chars().any(|char| match quote {
        Some(open) => {
            if char == open {
                quote = None;
            }
            false
        }
        None if matches!(char, '"' | '\'') => {
            quote = Some(char);
            false
        }
        None => matches!(char, '[' | '<'),
    })
}

#[cfg(test)]
mod tests;

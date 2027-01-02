//! XML, read over the tokens of `quick-xml`.
//!
//! The tokens say where each tag, comment, CDATA section and instruction
//! begins and ends, and whether an end tag closes the element that is
//! open. What a part says is read here, so that every byte of it is
//! accounted for.

use std::ops::Range;

use quick_xml::errors::{Error as Token, IllFormedError};
use quick_xml::events::Event as Tokens;

use crate::decode::{Mode, decode, is_char, literal};
use crate::error::{Error, Kind};
use crate::name::{is_name, is_space};
use crate::node::{Markup, Text};
use crate::options::{Doctype, Options};
use crate::reader::Event;
use crate::tag;

/// The state of an XML document being read.
#[derive(Debug)]
pub(crate) struct Xml<'t> {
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
    /// Whether elements nest however deep, while one is passed over.
    unbounded: bool,
    /// The start tag last refused for its depth, and whether it is written
    /// `<a/>`. The tokens are past it, so it is opened from here where the
    /// reader goes on.
    deep: Option<(Range<usize>, bool)>,
}

impl<'t> Xml<'t> {
    /// A reader at the start of `text`.
    pub(crate) fn new(text: &'t str, options: Options) -> Self {
        let body = text.strip_prefix('\u{feff}').unwrap_or(text);
        Self {
            text,
            skip: text.len().saturating_sub(body.len()),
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
            unbounded: false,
            deep: None,
        }
    }

    /// Has elements nest however deep, or no deeper than the options allow.
    pub(crate) const fn unbounded(&mut self, unbounded: bool) {
        self.unbounded = unbounded;
    }

    /// How many elements are open.
    pub(crate) const fn depth(&self) -> usize {
        self.held.len()
    }

    /// The next step through the document.
    pub(crate) fn next(&mut self) -> Result<Event<'t>, Error> {
        let read = self.step();
        // A step takes the tokens past the whole of the part it reads, or of
        // the part it found wrong. A text run, which they pass only once it
        // is read, is searched as it is read.
        match self.unallowed(self.position()) {
            Some(unallowed) => Err(unallowed),
            None => read,
        }
    }

    fn position(&self) -> usize {
        usize::try_from(self.lexer.buffer_position())
            .map_or(usize::MAX, |at| at.saturating_add(self.skip))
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
        let at = usize::try_from(self.lexer.error_position())
            .map_or(usize::MAX, |at| at.saturating_add(self.skip));
        self.wrong(kind, at)
    }

    fn step(&mut self) -> Result<Event<'t>, Error> {
        if let Some(at) = self.closing.take() {
            self.held.pop();
            return Ok(Event::End(at..at));
        }
        if let Some((outer, self_closing)) = self.deep.take() {
            return self.open(outer, self_closing);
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
            Tokens::Comment(_) => self.comment(outer),
            Tokens::PI(_) | Tokens::Decl(_) => self.instruction(outer),
            Tokens::DocType(content) => self.doctype(outer, content.len()),
            Tokens::Eof => self.end(),
        }
    }

    fn open(&mut self, outer: Range<usize>, self_closing: bool) -> Result<Event<'t>, Error> {
        if self.held.is_empty() && self.rooted {
            return Err(self.wrong(Kind::SecondRoot, outer.start));
        }
        if !self.unbounded && self.held.len() >= self.options.depth {
            let limit = self.options.depth;
            let refused = self.wrong(Kind::TooDeep { most: limit }, outer.start);
            self.deep = Some((outer, self_closing));
            return Err(refused);
        }
        let end = outer.end;
        let element = tag::start(self.text, outer, self_closing, self.options.entities)?;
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
                return Err(self.wrong(Kind::TooLong { most: limit }, at));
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
        let end = at.saturating_add(raw.len());
        // The tokens are taken past the run only once it is read, so it is
        // searched here.
        if let Some(unallowed) = self.unallowed(end) {
            return Err(unallowed);
        }
        if self.held.is_empty()
            && let Some(written) = raw.find(|char| !is_space(char))
        {
            return Err(self.wrong(Kind::OutsideRoot, at.saturating_add(written)));
        }
        // XML keeps `]]>` out of text, where it would read as the end of a
        // CDATA section that never began.
        if let Some(close) = raw.find("]]>") {
            return Err(self.wrong(Kind::Syntax, at.saturating_add(close)));
        }
        let said = decode(self.text, raw, at, Mode::Text(self.options.entities))?;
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
            mode: Mode::Text(self.options.entities),
        }))
    }

    fn cdata(&mut self, outer: Range<usize>) -> Result<Event<'t>, Error> {
        if self.held.is_empty() {
            return Err(self.wrong(Kind::OutsideRoot, outer.start));
        }
        let at = outer.start.saturating_add("<![CDATA[".len());
        let raw = self
            .text
            .get(at..outer.end.saturating_sub("]]>".len()))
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

    /// A comment at `outer`. XML keeps `--` out of one, so that it ends
    /// where every reader says it does, and so one that ends in `--->`,
    /// unless the reader is lenient.
    fn comment(&self, outer: Range<usize>) -> Result<Event<'t>, Error> {
        let comment = self.markup(outer, 4, 3);
        let dashed = self.markup(comment.outer(), 4, 2).as_str().find("--");
        match dashed {
            Some(at) if !self.options.lenient => {
                Err(self.wrong(Kind::Syntax, comment.inner().start.saturating_add(at)))
            }
            _ => Ok(Event::Comment(comment)),
        }
    }

    /// An instruction at `outer`, whose target is a name, or the document's
    /// declaration, which is at its very start or is none, but for white
    /// space before it where the reader is lenient. XML keeps the name
    /// `xml`, in any case, for the declaration.
    fn instruction(&self, outer: Range<usize>) -> Result<Event<'t>, Error> {
        let before = self.text.get(self.skip..outer.start).unwrap_or_default();
        let declares = before.is_empty() || self.options.lenient && before.chars().all(is_space);
        let instruction = self.markup(outer, 2, 2);
        let target = first_word(instruction.as_str());
        if is_name(target) && (!target.eq_ignore_ascii_case("xml") || declares && target == "xml") {
            return Ok(Event::Instruction(instruction));
        }
        Err(self.wrong(Kind::Syntax, instruction.outer().start))
    }

    /// A comment, an instruction or a declaration at `outer`, whose opening
    /// and closing are `open` and `close` bytes long.
    fn markup(&self, outer: Range<usize>, open: usize, close: usize) -> Markup<'t> {
        let at = outer.start.saturating_add(open);
        let raw = self
            .text
            .get(at..outer.end.saturating_sub(close))
            .unwrap_or_default();
        Markup { outer, at, raw }
    }

    /// A document type at `outer`, whose content after `<!DOCTYPE` and its
    /// space is `length` bytes long.
    fn doctype(&mut self, outer: Range<usize>, length: usize) -> Result<Event<'t>, Error> {
        let at = outer.end.saturating_sub(1).saturating_sub(length);
        let raw = self
            .text
            .get(at..outer.end.saturating_sub(1))
            .unwrap_or_default();
        let named = self.options.doctype == Doctype::Named && !self.begun && !declares(raw);
        if !named {
            return Err(self.wrong(Kind::Doctype, outer.start));
        }
        // The tokens take the keyword in any case, as HTML does, and with no
        // space or no name after it, as XML does not.
        let keyword = self.text.get(outer.start..at).unwrap_or_default();
        if !keyword.starts_with("<!DOCTYPE")
            || !keyword.ends_with(is_space)
            || !is_name(first_word(raw))
        {
            return Err(self.wrong(Kind::Syntax, outer.start));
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

/// What `raw` holds before its first space.
fn first_word(raw: &str) -> &str {
    raw.split(is_space).next().unwrap_or_default()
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

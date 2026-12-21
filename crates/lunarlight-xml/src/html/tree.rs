//! The elements open while HTML is read, and the events each token gives.
//!
//! A token can end several elements before it opens one, so the events it
//! gives wait in a queue, and the elements open are kept as they will be
//! once the queue is given. The depth a caller sees counts the events it
//! has been given.

use std::collections::VecDeque;
use std::ops::Range;

use crate::decode::{Chars, Mode, html, literal};
use crate::error::{Error, Kind};
use crate::html::lex::{self, Tag, Token, is_space};
use crate::html::names::{self, Name, Raw, Space};
use crate::html::quirks::quirky;
use crate::html::rules::Outcome;
use crate::node::{Element, Text};
use crate::options::Options;
use crate::reader::Event;

/// An element that is open.
#[derive(Debug)]
pub(super) struct Open<'t> {
    /// Its name as written, which an end tag of a name HTML does not treat
    /// apart is matched against.
    pub(super) written: &'t str,
    pub(super) name: Name,
    pub(super) space: Space,
    /// Whether it is a `MathML` `annotation-xml` whose encoding is HTML, in
    /// which HTML is read.
    point: bool,
    /// The bytes of text it holds directly.
    held: usize,
}

impl Open<'_> {
    /// Whether it is the HTML element `name`, which is folded.
    pub(super) fn is(&self, name: &str) -> bool {
        self.space == Space::Html && self.name.as_str() == name
    }

    /// Whether what it holds is read as HTML although it is in SVG or
    /// `MathML`: WHATWG's HTML integration point.
    pub(super) fn integrates(&self) -> bool {
        self.point
            || (self.space == Space::Svg
                && matches!(self.name.as_str(), "foreignobject" | "desc" | "title"))
    }
}

/// The state of an HTML document being read.
#[derive(Debug)]
pub(crate) struct Html<'t> {
    text: &'t str,
    options: Options,
    /// Where the next token starts.
    at: usize,
    /// The elements open once the queue is given, the innermost last.
    pub(super) open: Vec<Open<'t>>,
    queue: VecDeque<Event<'t>>,
    /// How many elements are open in the events given.
    given: usize,
    /// The element just opened whose text is raw, and how.
    raw: Option<(Raw, Name)>,
    /// Whether that element is read beside the deepest, past the depth,
    /// and so ends where its text does.
    beside: bool,
    /// Whether a browser reads the document in quirks mode, once the
    /// first thing that decides it is read.
    pub(super) quirks: Option<bool>,
    /// Whether a `head` has opened. A second is passed over.
    pub(super) head: bool,
}

impl<'t> Html<'t> {
    /// A reader at the start of `text`, after its byte order mark.
    pub(crate) fn new(text: &'t str, options: Options) -> Self {
        let at = text
            .len()
            .saturating_sub(text.strip_prefix('\u{feff}').unwrap_or(text).len());
        Self {
            text,
            options,
            at,
            open: Vec::new(),
            queue: VecDeque::new(),
            given: 0,
            raw: None,
            beside: false,
            quirks: None,
            head: false,
        }
    }

    /// How many elements are open, in the events given so far.
    pub(crate) const fn depth(&self) -> usize {
        self.given
    }

    /// The next step through the document.
    pub(crate) fn next(&mut self) -> Result<Event<'t>, Error> {
        if self.queue.is_empty() {
            self.step()?;
        }
        let event = self.queue.pop_front().unwrap_or(Event::Eof);
        match event {
            Event::Start(_) => self.given = self.given.saturating_add(1),
            Event::End(_) => self.given = self.given.saturating_sub(1),
            _ => {}
        }
        Ok(event)
    }

    /// Reads one token into the queue. At the end of the text, with no
    /// element open, it adds nothing, and the end is given.
    fn step(&mut self) -> Result<(), Error> {
        let at = self.at;
        if let Some((raw, name)) = self.raw.take() {
            let end = lex::raw_end(self.text, at, raw, name.as_str());
            let beside = std::mem::take(&mut self.beside);
            if end > at {
                self.at = end;
                let mode = if raw == Raw::Escapable {
                    Mode::Html
                } else {
                    Mode::Literal
                };
                self.give_text(at..end, mode)?;
            }
            if beside {
                // It is not open, so its end tag, read next, is stray.
                self.queue.push_back(Event::End(end..end));
            }
            if end > at || beside {
                return Ok(());
            }
        }
        let foreign = self
            .open
            .last()
            .is_some_and(|open| open.space != Space::Html);
        match lex::token(self.text, at, foreign)? {
            Token::Eof => {
                while !self.open.is_empty() {
                    self.pop(self.text.len());
                }
            }
            Token::Text(range) => return self.text(range),
            Token::Start(tag) => return self.start(tag),
            Token::End { outer, name } => self.end(outer, name),
            Token::Comment(markup) => {
                self.at = markup.outer.end;
                self.queue.push_back(Event::Comment(markup));
            }
            Token::Doctype(markup) => {
                self.at = markup.outer.end;
                self.quirks.get_or_insert_with(|| quirky(markup.raw));
                self.queue.push_back(Event::Doctype(markup));
            }
            Token::CData(outer, inner) => {
                self.at = outer.end;
                let raw = self.text.get(inner.clone()).unwrap_or_default();
                let said = literal(raw);
                self.hold(said.len(), outer.start)?;
                self.queue.push_back(Event::CData(Text {
                    outer,
                    at: inner.start,
                    raw,
                    said,
                    mode: Mode::Literal,
                }));
            }
            Token::Stray(outer) => {
                self.at = outer.end;
                self.queue.push_back(Event::Stray(outer));
            }
        }
        Ok(())
    }

    /// Text between tags. Where it says more than space, it ends a `head` or
    /// a `colgroup` it is in, at its first character that is not space: the
    /// space before that stays in the element, and is given first.
    fn text(&mut self, mut range: Range<usize>) -> Result<(), Error> {
        let raw = self.text.get(range.clone()).unwrap_or_default();
        if let Some(written) = first_said(raw) {
            self.quirks.get_or_insert(true);
            if self.ends_at_text() {
                if written > 0 {
                    range.end = range.start.saturating_add(written);
                } else {
                    self.pop(range.start);
                }
            }
        }
        self.at = range.end;
        self.give_text(range, Mode::Html)
    }

    fn ends_at_text(&self) -> bool {
        self.open
            .last()
            .is_some_and(|open| open.is("head") || open.is("colgroup"))
    }

    fn give_text(&mut self, range: Range<usize>, mode: Mode) -> Result<(), Error> {
        let raw = self.text.get(range.clone()).unwrap_or_default();
        let said = if mode == Mode::Literal {
            literal(raw)
        } else {
            html(raw, false)
        };
        self.hold(said.len(), range.start)?;
        self.queue.push_back(Event::Text(Text {
            at: range.start,
            outer: range,
            raw,
            said,
            mode,
        }));
        Ok(())
    }

    /// Adds `bytes` of text to what the innermost open element holds.
    fn hold(&mut self, bytes: usize, at: usize) -> Result<(), Error> {
        let limit = self.options.text;
        if let Some(open) = self.open.last_mut() {
            open.held = open.held.saturating_add(bytes);
            if open.held > limit {
                return Err(Error::new(Kind::TooLong { limit }, self.text, at));
            }
        }
        Ok(())
    }

    fn start(&mut self, tag: Tag<'t>) -> Result<(), Error> {
        self.at = tag.outer.end;
        self.quirks.get_or_insert(true);
        let name = Name::of(tag.name);
        let at = tag.outer.start;
        let (space, closed) = match self.place(name, &tag) {
            Outcome::Stray => {
                self.queue.push_back(Event::Stray(tag.outer));
                return Ok(());
            }
            Outcome::Open(space) => (space, false),
            Outcome::Closed => (Space::Html, true),
        };
        let beside = self.open.len() >= self.options.depth;
        if beside && !self.options.flat {
            let limit = self.options.depth;
            return Err(Error::new(Kind::TooDeep { limit }, self.text, at));
        }
        let end = tag.outer.end;
        let point = space == Space::Math
            && name.as_str() == "annotation-xml"
            && tag.attributes.iter().any(|attribute| {
                attribute.name.eq_ignore_ascii_case("encoding")
                    && ["text/html", "application/xhtml+xml"]
                        .iter()
                        .any(|encoding| attribute.value().eq_ignore_ascii_case(encoding))
            });
        // A void element, and one of SVG or MathML written with `/>`, is
        // closed by its own tag.
        let void = space == Space::Html && names::is_void(name);
        let self_closing = space != Space::Html && tag.slash;
        self.queue.push_back(Event::Start(Element {
            name: tag.name,
            start: tag.outer,
            end: None,
            self_closing,
            void,
            html: true,
            attributes: tag.attributes,
            content: Vec::new(),
        }));
        let raw = (space == Space::Html)
            .then(|| names::raw(name).map(|raw| (raw, name)))
            .flatten();
        if beside && raw.is_some() {
            // Its text is one token, which it holds before it ends. No
            // element whose text is raw is void or closed by its tag.
            self.raw = raw;
            self.beside = true;
            return Ok(());
        }
        if closed || void || self_closing || beside {
            self.queue.push_back(Event::End(end..end));
            return Ok(());
        }
        self.open.push(Open {
            written: tag.name,
            name,
            space,
            point,
            held: 0,
        });
        self.raw = raw;
        Ok(())
    }

    fn end(&mut self, outer: Range<usize>, written: &'t str) {
        self.at = outer.end;
        self.quirks.get_or_insert(true);
        let at = outer.start;
        match self.close(Name::of(written), written, at) {
            Some(index) => self.pop_until(index, at, Some(outer)),
            None => self.queue.push_back(Event::Stray(outer)),
        }
    }

    /// Closes the innermost open element, its end implied at `at`.
    pub(super) fn pop(&mut self, at: usize) {
        if self.open.pop().is_some() {
            self.queue.push_back(Event::End(at..at));
        }
    }

    /// Closes the element open at `index` and every element in it: those
    /// in it at `at`, and it at its end tag where it has one there.
    pub(super) fn pop_until(&mut self, index: usize, at: usize, tag: Option<Range<usize>>) {
        while self.open.len() > index.saturating_add(1) {
            self.pop(at);
        }
        if self.open.pop().is_some() {
            self.queue.push_back(Event::End(tag.unwrap_or(at..at)));
        }
    }
}

/// Where in `raw`, text of HTML, the first character it says that is not
/// space is written. A reference counts as what it says, since WHATWG's
/// tokenizer gives the tree the characters a reference says and not how it
/// is written: `&#10;` and `&Tab;` are space as a line feed and a tab
/// written as they are, and `&nbsp;` is not. No name says space and then
/// something else, so a reference is never cut in two.
fn first_said(raw: &str) -> Option<usize> {
    Chars::new(raw, 0, Mode::Html)
        .find(|(_, said)| !u8::try_from(*said).is_ok_and(is_space))
        .map(|(written, _)| written.start)
}

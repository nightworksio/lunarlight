//! The components of Vue.
//!
//! A component is a file of blocks: scripts, a template, styles. The scripts
//! are read as any other. A template is read as a row of tags, text and
//! expressions, from its start to its end: which element is in which is no
//! fact, so nothing here calls itself.

use std::ops::Range;

use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::element::quoted;
use super::{Dialect, Reader, SYNTAX};
use crate::place::Place;
use crate::{Argument, CallKind, CommentKind, Error, Kind, Position, Value};

/// The code of a block in a language that is not read.
const LANGUAGE: &str = "unknown-language";

/// An opening tag.
pub(super) struct Tag<'source> {
    pub(super) name: &'source str,
    pub(super) attributes: Vec<Attribute<'source>>,
    /// The byte after it.
    pub(super) end: usize,
    /// Whether nothing is in it: `<br />`.
    pub(super) empty: bool,
    /// Whether it ends before the source does.
    pub(super) closed: bool,
}

/// An attribute as it is written.
pub(super) struct Attribute<'source> {
    pub(super) name: &'source str,
    /// Where its name starts and ends.
    pub(super) named: Range<usize>,
    /// Its value with its quotes, where it has one.
    pub(super) value: Option<Range<usize>>,
}

impl<'source> Reader<'source, '_> {
    /// Reads a component.
    pub(super) fn component(&mut self) {
        let mut at = 0;
        while let Some(open) = self.next(at, "<") {
            let end = if self.follows(open, "<!--") {
                self.markup(open)
            } else if let Some(tag) = self.tag(open) {
                self.block(&tag)
            } else {
                open
            };
            // A comment and a block end past their `<`. The walk steps past
            // it whatever one answers, so it ends.
            at = end.max(open.saturating_add(1));
        }
    }

    /// Reads a block and answers the byte after what is in it.
    fn block(&mut self, tag: &Tag<'source>) -> usize {
        let start = tag.end;
        if tag.empty {
            return start;
        }
        let language = tag.attributes.iter().find(|held| held.name == "lang");
        let language = language.and_then(|language| self.inside(language.value.as_ref()?));
        match (tag.name, language) {
            ("template", None | Some("html")) => return self.template_block(start),
            ("template", Some(_)) => self.unknown(start),
            _ => {}
        }
        let end = self.close(start, tag.name);
        if tag.name == "script" {
            match Dialect::of(&format!(".{}", language.unwrap_or("js"))) {
                Some(dialect) => self.script(start..end, dialect.kind()),
                None => self.unknown(start),
            }
        }
        end
    }

    /// Keeps that the block before `at` is in a language that is not read.
    fn unknown(&mut self, at: usize) {
        self.facts.errors.push(Error {
            code: LANGUAGE,
            message: "the block is in a language that is not read".to_owned(),
            at: self.lines.locate(at..at),
        });
    }

    /// Where the block called `name` ends, whose inside starts at `start`.
    fn close(&mut self, start: usize, name: &str) -> usize {
        let end = format!("</{name}");
        self.next(start, &end)
            .unwrap_or_else(|| self.unclosed(start))
    }

    /// Reads a template from `start`, and answers where it ends.
    fn template_block(&mut self, start: usize) -> usize {
        let mut at = start;
        // The text that is being read.
        let mut text = start;
        // The templates inside it.
        let mut inner = 0_usize;
        while let Some(next) = self.mark(at) {
            let end = if self.follows(next, "{{") {
                self.shown(text, next);
                let start = next.saturating_add(2);
                match self.next(start, "}}") {
                    Some(end) => {
                        let place = Place::of(Position::Output);
                        self.template_expression(start..end, place, false);
                        end.saturating_add(2)
                    }
                    None => self.unclosed(next),
                }
            } else if self.follows(next, "<!--") {
                self.shown(text, next);
                self.markup(next)
            } else if self.follows(next, "</") {
                self.shown(text, next);
                if self.follows(next, "</template") {
                    if inner == 0 {
                        return next;
                    }
                    inner = inner.saturating_sub(1);
                }
                self.after(next, ">")
            } else if let Some(tag) = self.tag(next) {
                self.shown(text, next);
                if tag.name == "template" && !tag.empty {
                    inner = inner.saturating_add(1);
                }
                self.tagged(next, &tag);
                tag.end
            } else {
                // A `<` or a `{` that opens nothing is text.
                at = next.saturating_add(1);
                continue;
            };
            // Each of them ends past its mark. The walk steps past it
            // whatever one answers, so it ends.
            let end = end.max(next.saturating_add(1));
            (at, text) = (end, end);
        }
        self.shown(text, self.source.len());
        self.unclosed(start)
    }

    /// Keeps an element as a call, and reads its attributes.
    fn tagged(&mut self, start: usize, tag: &Tag<'source>) {
        let at = self.lines.locate(start..tag.end);
        let name = Some(tag.name.to_owned());
        let call = self.keep(CallKind::Element, name, None, Vec::new(), at);
        for (index, attribute) in tag.attributes.iter().enumerate() {
            let place = Place::of(Position::Argument { call, index });
            let given = self.bound(attribute, place);
            if let Some(call) = self.facts.calls.get_mut(call) {
                call.arguments.push(given);
            }
        }
    }

    /// Reads an attribute, which may be an expression.
    fn bound(&mut self, attribute: &Attribute<'source>, place: Place) -> Argument {
        let (name, kind) = directive(attribute.name);
        let Some(value) = attribute.value.clone() else {
            let kind = match kind {
                // `:id` is short for `:id="id"`.
                Directive::Bound => Kind::Name,
                _ => Kind::Boolean(true),
            };
            let at = self.lines.locate(attribute.named.clone());
            return Argument {
                name: Some(name),
                value: Value { at, kind },
                spread: false,
            };
        };
        let value = match kind {
            Directive::Text => {
                let at = self.lines.locate(value);
                let text = quoted(at.text(self.source).unwrap_or_default());
                self.literal(text.clone(), place, at);
                Value {
                    at,
                    kind: Kind::Text(text),
                }
            }
            Directive::Pattern => Value {
                at: self.lines.locate(value),
                kind: Kind::Other,
            },
            kind => {
                let mut held = self.unquoted(value);
                if matches!(kind, Directive::Each) {
                    held.start = self.each(held.clone());
                }
                self.template_expression(held, place, matches!(kind, Directive::Handler))
            }
        };
        let spread = name == "v-bind";
        Argument {
            name: (!spread).then_some(name),
            value,
            spread,
        }
    }

    /// Where the list starts in `item in list`.
    fn each(&self, held: Range<usize>) -> usize {
        let text = self.source.get(held.clone()).unwrap_or_default();
        let words = [" in ", " of "].into_iter();
        let word = words.filter_map(|word| text.find(word)).min();
        held.start
            .saturating_add(word.map_or(0, |word| word.saturating_add(4)))
    }

    /// Reads an expression of a template and answers what it is. A handler may
    /// hold statements instead.
    fn template_expression(&mut self, bytes: Range<usize>, place: Place, handler: bool) -> Value {
        let nothing = Value {
            at: self.lines.locate(bytes.clone()),
            kind: Kind::Other,
        };
        let source = self.source.get(bytes.clone()).unwrap_or_default();
        // Between parentheses, a `{` at its start opens an object.
        let held = format!("({source})");
        let before = bytes.start.saturating_sub(1);
        let whole = match self.safe(&held, before, SourceType::ts()) {
            Ok(safe) => safe == held,
            Err(error) => {
                self.facts.errors.push(error);
                return nothing;
            }
        };
        let arena = Allocator::default();
        let source = if whole { source } else { "" };
        match Parser::new(&arena, source, SourceType::ts()).parse_expression() {
            Ok(expression) => {
                self.base = bytes.start;
                self.expression(&expression, place);
                let value = self.value(&expression);
                if source.contains('/') {
                    self.expression_comments(source, before);
                }
                value
            }
            Err(_) if handler => {
                self.script(bytes, SourceType::ts());
                nothing
            }
            Err(_) => {
                self.facts.errors.push(Error {
                    code: SYNTAX,
                    message: "the expression cannot be read".to_owned(),
                    at: nothing.at,
                });
                nothing
            }
        }
    }

    /// Keeps the comments of an expression whose `source` follows the byte
    /// `before`. An expression is read without them, so it is read again
    /// as a program, which keeps them: between parentheses, the last on a
    /// line of its own so that a line comment ends before it.
    fn expression_comments(&mut self, source: &str, before: usize) {
        let held = format!("({source}\n)");
        let arena = Allocator::default();
        let parsed = Parser::new(&arena, &held, SourceType::ts()).parse();
        self.base = before;
        self.comments(&parsed.program);
    }

    /// The opening tag at `open`, if one is there. One that is never closed
    /// is an error.
    fn tag(&mut self, open: usize) -> Option<Tag<'source>> {
        let tag = opening(self.source, open)?;
        if !tag.closed {
            self.unclosed(open);
        }
        Some(tag)
    }

    /// The text of a value without its quotes.
    fn inside(&self, value: &Range<usize>) -> Option<&'source str> {
        self.source.get(self.unquoted(value.clone()))
    }

    /// The bytes of a value without its quotes.
    fn unquoted(&self, value: Range<usize>) -> Range<usize> {
        match self.source.as_bytes().get(value.start) {
            Some(b'"' | b'\'') => {
                value.start.saturating_add(1)
                    ..value
                        .end
                        .saturating_sub(1)
                        .max(value.start.saturating_add(1))
            }
            _ => value,
        }
    }

    /// Where `text` is next, from `at`.
    fn next(&self, at: usize, text: &str) -> Option<usize> {
        crate::location::next(self.source, at, text)
    }

    /// Where a tag or an expression may start next, from `at`.
    fn mark(&self, at: usize) -> Option<usize> {
        Some(at.saturating_add(self.source.get(at..)?.find(['<', '{'])?))
    }

    /// Whether `text` is at `at`.
    fn follows(&self, at: usize, text: &str) -> bool {
        let rest = self.source.get(at..);
        rest.is_some_and(|rest| rest.starts_with(text))
    }

    /// The byte after the next `text`, which ends what starts at `start`.
    fn after(&mut self, start: usize, text: &str) -> usize {
        match self.next(start, text) {
            Some(at) => at.saturating_add(text.len()),
            None => self.unclosed(start),
        }
    }

    /// Keeps the comment of markup at `open`, and answers the byte after it.
    /// One that is never closed runs to the end of the source.
    fn markup(&mut self, open: usize) -> usize {
        let end = self.after(open, "-->");
        let whole = self.source.get(open..end).unwrap_or_default();
        let at = self.lines.locate(open..end);
        self.facts
            .comment(CommentKind::Markup, whole, ("<!--", "-->"), at);
        end
    }

    /// Keeps that what starts at `start` does not end, and answers the end of
    /// the source.
    fn unclosed(&mut self, start: usize) -> usize {
        self.facts.errors.push(Error {
            code: SYNTAX,
            message: "nothing closes this".to_owned(),
            at: self.lines.locate(start..start),
        });
        self.source.len()
    }
}

/// How the value of an attribute is read.
enum Directive {
    /// As text.
    Text,
    /// As an expression.
    Bound,
    /// As an expression, or as statements.
    Handler,
    /// As `item in list`.
    Each,
    /// As names that are given a value here, which are no fact.
    Pattern,
    /// As an expression that has no other name for it.
    Other,
}

/// The name of an attribute without its modifiers, and how its value is read.
fn directive(written: &str) -> (String, Directive) {
    let plain = written.split('.').next().unwrap_or_default();
    let of = |sign: &str, long: &str| {
        let short = plain.strip_prefix(sign);
        short
            .or_else(|| plain.strip_prefix(long))
            .map(str::to_owned)
    };
    if let Some(name) = of(":", "v-bind:") {
        (name, Directive::Bound)
    } else if let Some(name) = of("@", "v-on:") {
        (format!("@{name}"), Directive::Handler)
    } else if let Some(name) = of("#", "v-slot") {
        let name = match name.trim_start_matches(':') {
            "" => "default",
            name => name,
        };
        (format!("#{name}"), Directive::Pattern)
    } else if plain == "v-for" {
        (plain.to_owned(), Directive::Each)
    } else if plain.starts_with("v-") {
        (plain.to_owned(), Directive::Other)
    } else {
        (written.to_owned(), Directive::Text)
    }
}

/// Whether `byte` is blank space between attributes.
fn blank(byte: u8) -> bool {
    byte.is_ascii_whitespace()
}

/// The first byte from `at` for which `stop` answers yes, or the end.
fn until(source: &str, at: usize, stop: impl Fn(u8) -> bool) -> usize {
    let rest = source.as_bytes().get(at..).unwrap_or_default();
    at.saturating_add(
        rest.iter()
            .position(|byte| stop(*byte))
            .unwrap_or(rest.len()),
    )
}

/// The opening tag at `open` of `source`, if one is there.
pub(super) fn opening(source: &str, open: usize) -> Option<Tag<'_>> {
    let start = open.saturating_add(1);
    let first = source.as_bytes().get(start)?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let mut at = until(source, start, |byte| {
        blank(byte) || matches!(byte, b'/' | b'>')
    });
    let name = source.get(start..at)?;
    let mut attributes = Vec::new();
    let mut closed = true;
    loop {
        at = until(source, at, |byte| !blank(byte) && byte != b'/');
        match source.as_bytes().get(at) {
            None => {
                closed = false;
                break;
            }
            Some(b'>') => {
                at = at.saturating_add(1);
                break;
            }
            Some(_) => {}
        }
        let ends = |byte| blank(byte) || matches!(byte, b'/' | b'>' | b'=');
        let named = at..until(source, at.saturating_add(1), ends);
        let equals = until(source, named.end, |byte| !blank(byte));
        at = named.end;
        let mut value = None;
        if source.as_bytes().get(equals) == Some(&b'=') {
            let start = until(source, equals.saturating_add(1), |byte| !blank(byte));
            at = match source.as_bytes().get(start) {
                Some(quote @ (b'"' | b'\'')) => {
                    let end = until(source, start.saturating_add(1), |byte| byte == *quote);
                    source.len().min(end.saturating_add(1))
                }
                _ => until(source, start, |byte| blank(byte) || byte == b'>'),
            };
            value = Some(start..at);
        }
        attributes.push(Attribute {
            name: source.get(named.clone()).unwrap_or_default(),
            named,
            value,
        });
    }
    Some(Tag {
        name,
        attributes,
        end: at,
        empty: source.get(..at)?.ends_with("/>"),
        closed,
    })
}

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
use super::parts::{Component, Template, Top, Within, unquoted};
use super::{Dialect, Reader};
use crate::markup::{Attribute, Tag};
use crate::place::Place;
use crate::{Argument, CallKind, CommentKind, Error, ErrorKind, Kind, Position, Reason, Value};

impl<'source> Reader<'source, '_> {
    /// Reads a component.
    pub(super) fn component(&mut self) {
        let source = self.source;
        for part in (Component { source, at: 0 }) {
            if !part.closed {
                self.unclosed(part.bytes.start);
            }
            match part.what {
                Top::Comment => self.markup(part.bytes),
                Top::Block {
                    tag,
                    language,
                    inside,
                    closed,
                } => {
                    if tag.name == "template" && !tag.empty {
                        self.template_block(language, inside, closed);
                        continue;
                    }
                    if !closed {
                        self.unclosed(inside.start);
                    }
                    if tag.name == "script" && !tag.empty {
                        self.script_block(language, inside);
                    }
                }
            }
        }
    }

    /// Reads what is `inside` a script in `language`.
    fn script_block(&mut self, language: Option<&str>, inside: Range<usize>) {
        match Dialect::of(&format!(".{}", language.unwrap_or("js"))) {
            Some(dialect) => self.script(inside, dialect.kind()),
            None => self.unknown(inside.start),
        }
    }

    /// Keeps that the block before `at` is in a language that is not read.
    fn unknown(&mut self, at: usize) {
        let at = self.lines.locate(at..at);
        let error = Error::new(ErrorKind::UnknownLanguage, Reason::Language, at);
        self.facts.errors.push(error);
    }

    /// Reads what is `inside` a template in `language`, which a tag closes
    /// where `closed` says so.
    fn template_block(&mut self, language: Option<&str>, inside: Range<usize>, closed: bool) {
        if language.is_none_or(|language| language == "html") {
            self.template_inside(inside.clone());
        } else {
            self.unknown(inside.start);
        }
        if !closed {
            self.unclosed(inside.start);
        }
    }

    /// Reads the text, the expressions and the elements `inside` a template.
    fn template_inside(&mut self, inside: Range<usize>) {
        // Where the text starts that is being read.
        let mut text = inside.start;
        for part in Template::new(self.source, inside.start) {
            let Range { start, end } = part.bytes;
            if matches!(part.what, Within::End) {
                break;
            }
            self.shown(text, start);
            if !part.closed {
                self.unclosed(start);
            }
            match part.what {
                Within::Comment => self.markup(start..end),
                Within::Echo if part.closed => {
                    let held = start.saturating_add(2)..end.saturating_sub(2);
                    self.template_expression(held, Place::of(Position::Output), false);
                }
                Within::Element(tag) => self.tagged(start, &tag),
                Within::Echo | Within::Closing | Within::End => {}
            }
            text = end;
        }
        self.shown(text, inside.end);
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
    fn bound(&mut self, attribute: &Attribute, place: Place) -> Argument {
        let (name, kind) = directive(attribute.name(self.source));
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
                let mut held = unquoted(self.source, value);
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
                // A comment opens with `//` or `/*`: a division or a path in
                // a string is read once.
                if source.contains("//") || source.contains("/*") {
                    self.expression_comments(source, before);
                }
                value
            }
            Err(_) if handler => {
                self.script(bytes, SourceType::ts());
                nothing
            }
            Err(_) => {
                let error = Error::new(ErrorKind::Syntax, Reason::Expression, nothing.at);
                self.facts.errors.push(error);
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

    /// Keeps the comment of markup at `bytes`.
    fn markup(&mut self, bytes: Range<usize>) {
        let whole = self.source.get(bytes.clone()).unwrap_or_default();
        let at = self.lines.locate(bytes);
        self.facts
            .comment(CommentKind::Markup, whole, ("<!--", "-->"), at);
    }

    /// Keeps that what starts at `start` does not end.
    fn unclosed(&mut self, start: usize) {
        let at = self.lines.locate(start..start);
        let error = Error::new(ErrorKind::Syntax, Reason::Unclosed, at);
        self.facts.errors.push(error);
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

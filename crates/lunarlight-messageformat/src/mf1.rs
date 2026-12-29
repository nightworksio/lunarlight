//! Reading MF1, as ICU reads it.
//!
//! What it asks for is written in the tree as the functions of MF2 that do it,
//! so nothing after this has to know which of the two it was.

use crate::name::{in_name, normal};
use crate::number::Number;
use crate::reader::Reader;
use crate::tree::{
    Expression, Function, Key, Message, Operand, Part, Pattern, Select, Setting, Span, Text,
    Variant,
};
use crate::{ErrorKind, Expected, MessageError};

type Read<T> = Result<T, MessageError>;

/// Reads what a message says.
pub(crate) fn parse(text: &str) -> Result<Pattern, Vec<MessageError>> {
    let mut reader = Reader::new(text);
    let pattern = reader.message(0, None);
    reader.finish(pattern)
}

/// Whether it may be in the name of an argument, a type or a case, which has
/// no punctuation but `_`.
fn in_word(character: char) -> bool {
    in_name(character) && !matches!(character, '+' | '-' | '.')
}

fn is_blank(character: char) -> bool {
    character.is_whitespace() || matches!(character, '\u{200E}' | '\u{200F}')
}

/// What formats a value of this type in this style.
fn formatted(kind: &str, style: &str, span: &Span) -> Function {
    let (name, options): (_, &[_]) = match (kind, style) {
        ("number", "") => ("number", &[]),
        ("number", "integer") => ("integer", &[]),
        ("number", "percent") => ("percent", &[]),
        ("date", "" | "medium") => ("date", &[]),
        ("date", "short") => ("date", &[("length", "short")]),
        ("date", "long") => ("date", &[("length", "long")]),
        ("date", "full") => (
            "date",
            &[("fields", "year-month-day-weekday"), ("length", "long")],
        ),
        ("time", "" | "medium") => ("time", &[("precision", "second")]),
        ("time", "short") => ("time", &[]),
        _ => return function(&format!("icu:{kind}"), &[("style", style)], span),
    };
    function(name, options, span)
}

fn function(name: &str, options: &[(&str, &str)], span: &Span) -> Function {
    let options = options.iter().map(|(name, value)| Setting {
        name: (*name).to_owned(),
        value: Operand::Literal((*value).to_owned()),
        span: span.clone(),
    });
    Function {
        name: name.to_owned(),
        options: options.collect(),
    }
}

fn expression(name: &str, function: Option<Function>, span: Span) -> Expression {
    Expression {
        operand: Some(Operand::Variable(name.to_owned())),
        function,
        attributes: Vec::new(),
        span,
    }
}

/// What the variants of an argument are chosen by.
struct Cases {
    /// With an offset there are two: the value itself for `=1`, and the value
    /// less the offset for a category.
    selectors: Vec<Expression>,
    /// What `#` is in the variants of a plural.
    hash: Option<Expression>,
}

impl Cases {
    fn of(name: &str, kind: &str, offset: u8, span: &Span) -> Self {
        let select = |how| ("select", how);
        let ordinal = (kind == "selectordinal").then_some(select("ordinal"));
        let ordinal = ordinal.as_slice();
        let by = |called, options: &[_]| {
            let function = function(called, options, span);
            expression(name, Some(function), span.clone())
        };
        if kind == "select" {
            return Self {
                selectors: vec![by("string", &[])],
                hash: None,
            };
        }
        if offset == 0 {
            return Self {
                selectors: vec![by("number", ordinal)],
                hash: Some(by("number", &[])),
            };
        }
        let offset = offset.to_string();
        let subtract = [("subtract", offset.as_str())];
        Self {
            selectors: vec![
                by("number", &[select("exact")]),
                by("offset", &[&subtract, ordinal].concat()),
            ],
            hash: Some(by("offset", &subtract)),
        }
    }

    /// The keys of a variant for exactly this number, or for this category.
    fn keys(&self, key: Key, exact: bool) -> Vec<Key> {
        if self.selectors.len() == 1 {
            vec![key]
        } else if exact {
            vec![key, Key::Any]
        } else {
            vec![Key::Any, key]
        }
    }
}

impl<'t> Reader<'t> {
    /// A message within `depth` others. A `hash` is what `#` is in it.
    fn message(&mut self, depth: usize, hash: Option<&Expression>) -> Pattern {
        let mut pattern = Pattern::new();
        loop {
            let start = self.at();
            let text = self.words(depth, hash.is_some());
            if start < self.at() {
                let span = self.since(start);
                pattern.push(Part::Text(Text { text, span }));
            }
            let start = self.at();
            if self.eat("{") {
                match self.argument(start, depth) {
                    Ok(part) => pattern.push(part),
                    Err(error) => {
                        self.fail(error);
                        self.leave();
                    }
                }
            } else if let Some(hash) = hash.filter(|_| self.eat("#")) {
                let span = self.since(start);
                let hash = hash.clone();
                pattern.push(Part::Expression(Expression { span, ..hash }));
            } else {
                return pattern;
            }
        }
    }

    /// Text, to the next character that is not. An apostrophe makes text of
    /// the characters after it when the first of them would not be, and is
    /// itself text otherwise.
    fn words(&mut self, depth: usize, hash: bool) -> String {
        let is_syntax = |next| matches!(next, '{' | '}') || (hash && next == '#');
        let mut text = String::new();
        loop {
            text.push_str(
                self.take(|next| next != '\'' && (!is_syntax(next) || (next == '}' && depth == 0))),
            );
            if !self.eat("'") {
                return text;
            }
            if self.peek().is_some_and(is_syntax) {
                text.push_str(self.take(|next| next != '\''));
                while self.eat("''") {
                    text.push('\'');
                    text.push_str(self.take(|next| next != '\''));
                }
                self.eat("'");
            } else {
                self.eat("'");
                text.push('\'');
            }
        }
    }

    /// Goes on after the `}` of the argument this is in.
    fn leave(&mut self) {
        let mut within = 1_usize;
        while within > 0 {
            match self.rest.next() {
                Some('{') => within = within.saturating_add(1),
                Some('}') => within = within.saturating_sub(1),
                Some(_) => {}
                None => return,
            }
        }
    }

    /// What is after a `{`, with its `}`.
    fn argument(&mut self, start: usize, depth: usize) -> Read<Part> {
        let name = normal(self.word(Expected::ArgumentName)?);
        if self.eat("}") {
            let span = self.since(start);
            return Ok(Part::Expression(expression(&name, None, span)));
        }
        self.need(",", Expected::CommaOrClose)?;
        self.blank();
        let named = self.at();
        let kind = self.word(Expected::Type)?.to_ascii_lowercase();
        match kind.as_str() {
            "plural" | "selectordinal" | "select" => {
                self.need(",", Expected::CommaAndCases)?;
                self.select(start, &name, &kind, depth).map(Part::Select)
            }
            "choice" => Err(MessageError {
                reason: ErrorKind::Syntax {
                    expected: Expected::PluralOrSelect,
                },
                span: named..named.saturating_add(kind.len()),
            }),
            _ => {
                let style = if self.eat(",") { self.style() } else { "" };
                self.need("}", Expected::CommaOrClose)?;
                let span = self.since(start);
                let function = formatted(&kind, style, &span);
                Ok(Part::Expression(expression(&name, Some(function), span)))
            }
        }
    }

    /// The style of a type, to the `}` of its argument. It may have braces and
    /// quoted text of its own.
    fn style(&mut self) -> &'t str {
        let text = self.rest.as_str();
        let start = self.at();
        let mut quoted = false;
        let mut within = 0_usize;
        while let Some(next) = self.peek() {
            match next {
                '\'' => quoted = !quoted,
                '{' if !quoted => within = within.saturating_add(1),
                '}' if !quoted && within == 0 => break,
                '}' if !quoted => within = within.saturating_sub(1),
                _ => {}
            }
            self.rest.next();
        }
        let style = text.get(..self.at().saturating_sub(start));
        style.unwrap_or_default().trim()
    }

    /// A word, and the white space around it.
    fn word(&mut self, expected: Expected) -> Read<&'t str> {
        self.blank();
        let word = self.take(in_word);
        if word.is_empty() {
            return Err(self.expected(expected));
        }
        self.blank();
        Ok(word)
    }

    fn blank(&mut self) {
        self.take(is_blank);
    }

    fn select(&mut self, start: usize, name: &str, kind: &str, depth: usize) -> Read<Select> {
        self.blank();
        let numeric = kind != "select";
        let offset = if numeric && self.eat("offset:") {
            self.blank();
            let error = self.expected(Expected::NumberUnderHundred);
            let offset = self.take(|next| next.is_ascii_digit()).parse();
            offset.ok().filter(|offset| *offset < 100).ok_or(error)?
        } else {
            0
        };
        let cases = Cases::of(name, kind, offset, &self.since(start));
        let mut variants = Vec::new();
        self.blank();
        while !self.eat("}") {
            variants.push(self.case(&cases, numeric, depth)?);
            self.blank();
        }
        Ok(Select {
            selectors: cases.selectors,
            variants,
            span: self.since(start),
        })
    }

    fn case(&mut self, cases: &Cases, numeric: bool, depth: usize) -> Read<Variant> {
        let start = self.at();
        let exact = numeric && self.eat("=");
        let key = if exact {
            let error = self.expected(Expected::Number);
            let number = self.take(|next| next.is_ascii_digit() || matches!(next, '-' | '.'));
            let number: Number = number.parse().map_err(|_| error)?;
            self.blank();
            Key::Literal(number.shortest())
        } else {
            match self.word(Expected::CaseOrClose)? {
                "other" => Key::Any,
                word => Key::Literal(normal(word)),
            }
        };
        if depth == Message::MOST_DEPTH {
            return Err(MessageError {
                reason: ErrorKind::TooDeep,
                span: self.since(start),
            });
        }
        self.need("{", Expected::Nested)?;
        let pattern = self.message(depth.saturating_add(1), cases.hash.as_ref());
        self.need("}", Expected::Close)?;
        Ok(Variant {
            keys: cases.keys(key, exact),
            pattern,
            span: self.since(start),
        })
    }
}

#[cfg(test)]
mod tests;

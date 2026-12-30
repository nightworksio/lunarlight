//! Reading MF2.

use crate::name::{in_name, is_bidi, is_space, normal, starts_name};
use crate::place::Starts;
use crate::reader::Reader;
use crate::tree::{
    Attribute, Declaration, Expression, Function, Key, Markup, MarkupKind, Operand, Part, Pattern,
    Select, Setting, Text, Variant,
};
use crate::{ErrorKind, Expected, MessageError};

type Read<T> = Result<T, MessageError>;

/// What a statement starts with, or the pattern after them.
const STATEMENTS: [&str; 4] = [".input", ".local", ".match", "{{"];

/// Reads a message: its declarations, and what it says.
pub(crate) fn parse(
    text: &str,
    starts: &Starts,
) -> Result<(Vec<Declaration>, Pattern), Vec<MessageError>> {
    let mut reader = Reader::new(text, starts);
    let start = text.trim_start_matches(|next| is_space(next) || is_bidi(next));
    let message = if start.starts_with('.') || start.starts_with("{{") {
        reader.complex()
    } else {
        (Vec::new(), reader.pattern(false))
    };
    reader.finish(message)
}

impl Reader<'_> {
    /// A message that starts with declarations, or whose pattern is quoted.
    fn complex(&mut self) -> (Vec<Declaration>, Pattern) {
        let mut declarations = Vec::new();
        loop {
            self.space();
            let start = self.at();
            let read = if self.eat(".input") {
                self.input(start).map(|read| declarations.push(read))
            } else if self.eat(".local") {
                self.local(start).map(|read| declarations.push(read))
            } else if self.eat(".match") {
                match self.matcher(start) {
                    Ok(select) => return (declarations, vec![Part::Select(select)]),
                    Err(error) => Err(error),
                }
            } else if self.eat("{{") {
                let pattern = self.pattern(true);
                self.space();
                if self.peek().is_some() {
                    self.errors.push(self.expected(Expected::End));
                }
                return (declarations, pattern);
            } else {
                Err(self.expected(Expected::DeclarationOrPattern))
            };
            if let Err(error) = read {
                self.fail(error);
                self.resume(&STATEMENTS);
                if self.peek().is_none() {
                    return (declarations, Vec::new());
                }
            }
        }
    }

    fn input(&mut self, start: usize) -> Read<Declaration> {
        self.space();
        let value = self.braced()?;
        let Some(Operand::Variable(name)) = value.operand.clone() else {
            return Err(self.error(
                ErrorKind::Syntax {
                    expected: Expected::Variable,
                },
                &value.span,
            ));
        };
        Ok(Declaration {
            name,
            value,
            input: true,
            span: self.since(start),
        })
    }

    fn local(&mut self, start: usize) -> Read<Declaration> {
        if !self.space() {
            return Err(self.expected(Expected::Space));
        }
        self.need("$", Expected::Variable)?;
        let name = self.name()?;
        self.space();
        self.need("=", Expected::Equals)?;
        self.space();
        Ok(Declaration {
            name,
            value: self.braced()?,
            input: false,
            span: self.since(start),
        })
    }

    fn braced(&mut self) -> Read<Expression> {
        let start = self.at();
        self.need("{", Expected::Expression)?;
        self.space();
        self.expression(start)
    }

    fn matcher(&mut self, start: usize) -> Read<Select> {
        let mut selectors = Vec::new();
        let mut spaced = self.space();
        while spaced && self.peek() == Some('$') {
            let start = self.at();
            self.rest.next();
            selectors.push(Expression {
                operand: Some(Operand::Variable(self.name()?)),
                function: None,
                attributes: Vec::new(),
                span: self.since(start),
            });
            spaced = self.space();
        }
        if selectors.is_empty() {
            return Err(self.expected(Expected::SpaceAndVariable));
        }
        if !spaced {
            return Err(self.expected(Expected::SpaceAndVariant));
        }
        let mut variants = Vec::new();
        loop {
            match self.variant() {
                Ok(variant) => variants.push(variant),
                Err(error) => {
                    self.fail(error);
                    self.resume(&["{{"]);
                    if self.eat("{{") {
                        self.pattern(true);
                    }
                }
            }
            self.space();
            if self.peek().is_none() {
                return Ok(Select {
                    selectors,
                    variants,
                    span: self.since(start),
                });
            }
        }
    }

    fn variant(&mut self) -> Read<Variant> {
        let start = self.at();
        let mut keys = Vec::new();
        let mut spaced = true;
        while !self.eat("{{") {
            if !spaced {
                return Err(self.expected(Expected::SpaceOrPattern));
            }
            keys.push(if self.eat("*") {
                Key::Any
            } else {
                Key::Literal(normal(&self.literal()?))
            });
            spaced = self.space();
        }
        Ok(Variant {
            keys,
            pattern: self.pattern(true),
            span: self.since(start),
        })
    }

    /// What a message says, to its end or to the `}}` of a `quoted` one.
    fn pattern(&mut self, quoted: bool) -> Pattern {
        let mut pattern = Pattern::new();
        loop {
            let start = self.at();
            let text = self.text();
            if start < self.at() {
                let span = self.since(start);
                pattern.push(Part::Text(Text { text, span }));
            }
            let start = self.at();
            if quoted && self.eat("}}") {
                return pattern;
            }
            match self.rest.next() {
                Some('{') => match self.placeholder(start) {
                    Ok(part) => pattern.push(part),
                    Err(error) => {
                        self.fail(error);
                        self.resume(&["{", "}"]);
                        self.eat("}");
                    }
                },
                Some(_) => {
                    let error = self.error(
                        ErrorKind::Syntax {
                            expected: Expected::Escape,
                        },
                        &self.since(start),
                    );
                    self.errors.push(error);
                }
                None => {
                    if quoted {
                        self.errors.push(self.expected(Expected::ClosePattern));
                    }
                    return pattern;
                }
            }
        }
    }

    /// Text, to the next character that is not.
    fn text(&mut self) -> String {
        let mut text = String::new();
        loop {
            text.push_str(self.take(|next| !matches!(next, '\0' | '\\' | '{' | '}')));
            match self.escaped() {
                Some(escaped) => text.push(escaped),
                None => return text,
            }
        }
    }

    /// A character that is written with a `\` before it.
    fn escaped(&mut self) -> Option<char> {
        let escaped = self.rest.as_str().strip_prefix('\\')?;
        let character = escaped.chars().next()?;
        if !matches!(character, '\\' | '{' | '|' | '}') {
            return None;
        }
        self.rest.nth(1)
    }

    /// What is after a `{`, with its `}`.
    fn placeholder(&mut self, start: usize) -> Read<Part> {
        self.space();
        if self.eat("#") {
            self.markup(start, MarkupKind::Open).map(Part::Markup)
        } else if self.eat("/") {
            self.markup(start, MarkupKind::Close).map(Part::Markup)
        } else {
            self.expression(start).map(Part::Expression)
        }
    }

    fn markup(&mut self, start: usize, kind: MarkupKind) -> Read<Markup> {
        let name = self.identifier()?;
        let options = self.options()?;
        let attributes = self.attributes()?;
        self.space();
        let alone = kind == MarkupKind::Open && self.eat("/");
        self.need("}", Expected::Close)?;
        Ok(Markup {
            kind: if alone { MarkupKind::Standalone } else { kind },
            name,
            options,
            attributes,
            span: self.since(start),
        })
    }

    fn expression(&mut self, start: usize) -> Read<Expression> {
        let operand = match self.peek() {
            Some(':') => None,
            Some('$') => {
                self.rest.next();
                Some(Operand::Variable(self.name()?))
            }
            _ => Some(Operand::Literal(self.literal()?)),
        };
        let function = if operand.is_none() || self.after_space(|next| next == ':') {
            self.need(":", Expected::Function)?;
            Some(Function {
                name: self.identifier()?,
                options: self.options()?,
            })
        } else {
            None
        };
        let attributes = self.attributes()?;
        self.space();
        self.need("}", Expected::Close)?;
        Ok(Expression {
            operand,
            function,
            attributes,
            span: self.since(start),
        })
    }

    fn options(&mut self) -> Read<Vec<Setting>> {
        let mut options = Vec::new();
        while self.after_space(starts_name) {
            let start = self.at();
            let name = self.identifier()?;
            self.space();
            self.need("=", Expected::Equals)?;
            self.space();
            let value = if self.eat("$") {
                Operand::Variable(self.name()?)
            } else {
                Operand::Literal(self.literal()?)
            };
            let span = self.since(start);
            options.push(Setting { name, value, span });
        }
        Ok(options)
    }

    fn attributes(&mut self) -> Read<Vec<Attribute>> {
        let mut attributes = Vec::new();
        while self.after_space(|next| next == '@') {
            self.rest.next();
            let name = self.identifier()?;
            let before = self.rest.clone();
            self.space();
            let value = if self.eat("=") {
                self.space();
                Some(self.literal()?)
            } else {
                self.rest = before;
                None
            };
            attributes.push(Attribute { name, value });
        }
        Ok(attributes)
    }

    fn identifier(&mut self) -> Read<String> {
        let name = self.name()?;
        if self.eat(":") {
            return Ok(format!("{name}:{}", self.name()?));
        }
        Ok(name)
    }

    /// A name, which may have one mark of direction before it and after it.
    fn name(&mut self) -> Read<String> {
        self.bidi();
        if !self.peek().is_some_and(starts_name) {
            return Err(self.expected(Expected::Name));
        }
        let name = self.take(in_name);
        self.bidi();
        Ok(normal(name))
    }

    fn bidi(&mut self) {
        if self.peek().is_some_and(is_bidi) {
            self.rest.next();
        }
    }

    /// A value, with or without its quotes.
    fn literal(&mut self) -> Read<String> {
        if !self.eat("|") {
            let literal = self.take(in_name);
            if literal.is_empty() {
                return Err(self.expected(Expected::Value));
            }
            return Ok(literal.to_owned());
        }
        let mut literal = String::new();
        loop {
            literal.push_str(self.take(|next| !matches!(next, '\0' | '\\' | '|')));
            if self.eat("|") {
                return Ok(literal);
            }
            match self.escaped() {
                Some(escaped) => literal.push(escaped),
                None => return Err(self.expected(Expected::CloseQuote)),
            }
        }
    }

    /// Passes over white space and marks of direction, and answers whether
    /// there was white space.
    fn space(&mut self) -> bool {
        self.take(|next| is_space(next) || is_bidi(next))
            .contains(is_space)
    }

    /// Passes over white space when there is some and a `wanted` character
    /// is after it.
    fn after_space(&mut self, wanted: impl Fn(char) -> bool) -> bool {
        let before = self.rest.clone();
        let found = self.space() && self.peek().is_some_and(wanted);
        if !found {
            self.rest = before;
        }
        found
    }
}

#[cfg(test)]
mod tests;

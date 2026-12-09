//! Writing a message.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::rc::Rc;

use lunarlight_locale::Tag;

use crate::function::{self, Call, Direction, Functions, Options, Resolved};
use crate::number::is_number;
use crate::tree::{Expression, Function, Key, Markup, Operand, Part, Setting, Span, Variant};
use crate::{
    Arguments, Category, ErrorKind, FunctionErrorKind, MarkupKind, Message, MessageError, Syntax,
    Value, localize, numeric,
};

/// Writes messages of one locale.
///
/// ```
/// use lunarlight_messageformat::{Arguments, Formatter, Message, Syntax};
///
/// let text = "{n, plural, one {# bestand} other {# bestanden}}";
/// let message = Message::parse(text, Syntax::One).unwrap();
/// let formatter = Formatter::new("nl".parse()?);
/// let written = formatter.format(&message, &Arguments::new().with("n", 2));
/// assert_eq!(written.to_string(), "2 bestanden");
/// # Ok::<(), lunarlight_locale::TagError>(())
/// ```
pub struct Formatter<'f> {
    locale: Tag,
    isolate: Option<bool>,
    functions: &'f dyn Functions,
}

impl<'f> Formatter<'f> {
    /// How many bytes of values are written before the rest are left out. A
    /// short message can use a long value very often.
    pub const MOST_BYTES: usize = 1_048_576;

    /// How many times one message calls the application's functions: a
    /// call past it is not made, and is an error of its own. No message a
    /// translator writes calls them as often, and a host that is asked each
    /// call across a boundary that cannot call back writes the message once
    /// for each one, so the bound is what keeps a message of
    /// [`Message::MOST_BYTES`] from being written thousands of times.
    pub const MOST_CALLS: usize = 64;

    /// Writes messages of this locale.
    #[must_use]
    pub fn new(locale: Tag) -> Self {
        Self {
            locale,
            isolate: None,
            functions: &(),
        }
    }

    /// Whether the characters that keep a value which is read in another
    /// direction from moving the text around it are written. They are in MF2
    /// and not in MF1, unless this says otherwise. A page has its own way:
    /// the `dir` of an element.
    #[must_use]
    pub fn isolating(mut self, isolate: bool) -> Self {
        self.isolate = Some(isolate);
        self
    }

    /// The functions messages can use beside those every message can.
    #[must_use]
    pub fn with(mut self, functions: &'f dyn Functions) -> Self {
        self.functions = functions;
        self
    }

    /// Writes `message` with these values.
    ///
    /// There is always an answer. What could not be written has its source in
    /// the place of it, in braces, and what was wrong is in the errors.
    #[must_use]
    pub fn format(&self, message: &Message, arguments: &Arguments) -> Formatted {
        let counted = Counted {
            functions: self.functions,
            left: Cell::new(Self::MOST_CALLS),
        };
        let mut writing = Writing {
            formatter: self,
            functions: &counted,
            arguments,
            declared: BTreeMap::new(),
            told: BTreeSet::new(),
            isolate: self.isolate.unwrap_or(message.syntax() == Syntax::Two),
            rtl: self.locale.direction() == Direction::Rtl,
            used: 0,
            written: Formatted::default(),
        };
        for declaration in message.declarations() {
            let found = writing.resolve(&declaration.value);
            writing.declared.insert(&declaration.name, found);
        }
        writing.pattern(message.pattern());
        writing.written
    }
}

/// A message that was written.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Formatted {
    /// Its parts. Its text is all of them together.
    pub parts: Vec<FormattedPart>,
    /// What was wrong.
    pub errors: Vec<MessageError>,
}

impl fmt::Display for Formatted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for part in &self.parts {
            match part {
                FormattedPart::Text(text) | FormattedPart::Value { text, .. } => {
                    f.write_str(text)?;
                }
                FormattedPart::Isolate(mark) => write!(f, "{mark}")?,
                FormattedPart::Markup { .. } => {}
                FormattedPart::Fallback(source) => write!(f, "{{{source}}}")?,
            }
        }
        Ok(())
    }
}

/// A part of a message that was written.
#[derive(Debug, Clone, PartialEq)]
pub enum FormattedPart {
    /// Text of the message itself.
    Text(String),
    /// A value.
    Value {
        /// How it is written.
        text: String,
        /// The `u:id` the message gives it.
        id: Option<String>,
        /// Which way it is read, when that is known.
        direction: Option<Direction>,
    },
    /// A character that says where text in another direction starts or ends.
    Isolate(char),
    /// A markup, which is no text.
    Markup {
        /// What it does.
        kind: MarkupKind,
        /// Its name.
        name: String,
        /// The `u:id` the message gives it.
        id: Option<String>,
        /// Its options.
        options: Options,
    },
    /// The source of a value there is none of, such as `$name`.
    Fallback(String),
}

/// What an expression is.
#[derive(Default)]
struct Found<'w> {
    /// Nothing, when there is no value.
    value: Option<Rc<Resolved>>,
    /// Its `u:id`.
    id: Option<String>,
    /// Which way it is read, when that is known.
    direction: Option<Direction>,
    /// Whether the message itself says which way that is.
    directed: bool,
    errors: Vec<MessageError>,
    /// The declared variables it is made of.
    from: Vec<&'w str>,
}

/// The application's functions, each call of them counted, and none made
/// once [`Formatter::MOST_CALLS`] were.
struct Counted<'f> {
    functions: &'f dyn Functions,
    left: Cell<usize>,
}

impl Counted<'_> {
    /// What the application's function of this name answers: a function it
    /// does not have is unknown, and each call past the bound is too many,
    /// which is the formatter's to say and no function's.
    fn call(&self, name: &str, call: &Call) -> Result<Resolved, ErrorKind> {
        let Some(left) = self.left.get().checked_sub(1) else {
            return Err(ErrorKind::TooManyCalls);
        };
        self.left.set(left);
        let answer = self.functions.call(name, call);
        answer
            .unwrap_or(Err(FunctionErrorKind::UnknownFunction))
            .map_err(ErrorKind::from)
    }
}

struct Writing<'w> {
    formatter: &'w Formatter<'w>,
    /// The application's functions, counted.
    functions: &'w Counted<'w>,
    arguments: &'w Arguments,
    declared: BTreeMap<&'w str, Found<'w>>,
    /// The declared variables whose errors are in the answer.
    told: BTreeSet<&'w str>,
    isolate: bool,
    rtl: bool,
    /// How many bytes the values that were used have together.
    used: usize,
    written: Formatted,
}

impl<'w> Writing<'w> {
    fn pattern(&mut self, pattern: &'w [Part]) {
        for part in pattern {
            match part {
                Part::Text(text) => {
                    let text = FormattedPart::Text(text.text.clone());
                    self.written.parts.push(text);
                }
                Part::Expression(expression) => self.expression(expression),
                Part::Markup(markup) => self.markup(markup),
                Part::Select(select) => {
                    let keys = self.selectors(&select.selectors);
                    if let Some(variant) = self.choose(&keys, &select.variants) {
                        self.pattern(&variant.pattern);
                    }
                }
            }
        }
    }

    fn expression(&mut self, expression: &'w Expression) {
        let found = self.resolve(expression);
        match found.value.as_deref().map(|value| &value.text) {
            Some(Ok(text)) => {
                let part = FormattedPart::Value {
                    text: text.clone(),
                    id: found.id.clone(),
                    direction: found.direction,
                };
                self.isolated(part, found.direction, found.directed);
            }
            none => {
                if let Some(Err(kind)) = none {
                    self.error(ErrorKind::from(*kind), &expression.span);
                }
                self.isolated(FormattedPart::Fallback(source(expression)), None, false);
            }
        }
        self.tell(found);
    }

    /// Adds a part that may be read in another direction than the message.
    fn isolated(&mut self, part: FormattedPart, direction: Option<Direction>, always: bool) {
        let mark = match direction {
            Some(Direction::Ltr) if !self.rtl && !always => None,
            Some(Direction::Ltr) => Some('\u{2066}'),
            Some(Direction::Rtl) => Some('\u{2067}'),
            None => Some('\u{2068}'),
        };
        let mark = mark.filter(|_| self.isolate);
        let parts = &mut self.written.parts;
        parts.extend(mark.map(FormattedPart::Isolate));
        parts.push(part);
        parts.extend(mark.map(|_| FormattedPart::Isolate('\u{2069}')));
    }

    fn markup(&mut self, markup: &'w Markup) {
        let mut found = Found::default();
        let (mut options, _) = self.options(&markup.options, &mut found);
        if options.remove("u:dir").is_some() {
            self.error(ErrorKind::BadOption, &markup.span);
        }
        self.written.parts.push(FormattedPart::Markup {
            kind: markup.kind,
            name: markup.name.clone(),
            id: options.remove("u:id"),
            options,
        });
        self.tell(found);
    }

    /// The keys each selector chooses, best first, and whether they are those
    /// of a number.
    fn selectors(&mut self, selectors: &'w [Expression]) -> Vec<(Vec<String>, bool)> {
        let mut keys = Vec::new();
        for selector in selectors {
            let found = self.resolve(selector);
            let value = found.value.as_deref();
            let number = value.is_some_and(|value| matches!(value.value, Value::Number(_)));
            let chooses = value.and_then(|value| value.chooses.clone());
            self.tell(found);
            if chooses.is_none() {
                self.error(ErrorKind::BadSelector, &selector.span);
            }
            keys.push((chooses.unwrap_or_default(), number));
        }
        keys
    }

    /// The best variant: the one whose first key is the best, then its second.
    fn choose(
        &mut self,
        keys: &[(Vec<String>, bool)],
        variants: &'w [Variant],
    ) -> Option<&'w Variant> {
        let mut matching = Vec::new();
        for variant in variants {
            let mut ranks = Vec::new();
            for ((chooses, number), key) in keys.iter().zip(&variant.keys) {
                let Key::Literal(key) = key else {
                    ranks.push(Some(usize::MAX));
                    continue;
                };
                if *number && !is_number(key) && Category::named(key).is_none() {
                    self.error(ErrorKind::BadVariantKey, &variant.span);
                }
                ranks.push(chooses.iter().position(|chosen| chosen == key));
            }
            let ranks: Option<Vec<_>> = ranks.into_iter().collect();
            matching.extend(ranks.map(|ranks| (ranks, variant)));
        }
        let best = matching.into_iter().min_by(|(a, _), (b, _)| a.cmp(b));
        best.map(|(_, variant)| variant)
    }

    fn resolve(&mut self, expression: &'w Expression) -> Found<'w> {
        let mut found = match &expression.operand {
            None => Found::default(),
            Some(Operand::Literal(text)) => Found {
                value: Some(Rc::new(Resolved::new(text.as_str().into(), text.clone()))),
                ..Found::default()
            },
            Some(Operand::Variable(name)) => self.variable(name, &expression.span),
        };
        if let Some(function) = &expression.function {
            let missing = expression.operand.is_some() && found.value.is_none();
            if !missing {
                self.call(function, &expression.span, &mut found);
            }
        }
        found
    }

    fn variable(&mut self, name: &'w str, span: &Span) -> Found<'w> {
        let failed = |kind| Found {
            errors: vec![MessageError {
                reason: kind,
                span: span.clone(),
            }],
            ..Found::default()
        };
        if self.used > Formatter::MOST_BYTES {
            return failed(ErrorKind::TooLong);
        }
        let found = if let Some(declared) = self.declared.get(name) {
            Found {
                value: declared.value.clone(),
                id: declared.id.clone(),
                direction: declared.direction,
                directed: declared.directed,
                errors: Vec::new(),
                from: vec![name],
            }
        } else if let Some(value) = self.arguments.get(name) {
            let value = self.given(value);
            Found {
                direction: value.direction,
                value: Some(Rc::new(value)),
                ..Found::default()
            }
        } else {
            failed(ErrorKind::UnresolvedVariable)
        };
        let text = found.value.as_ref().map(|value| &value.text);
        self.used = self
            .used
            .saturating_add(text.map_or(0, |text| text.as_ref().map_or(0, String::len)));
        found
    }

    /// A value the message was given, as it is when no function says how.
    fn given(&self, value: &Value) -> Resolved {
        let locale = &self.formatter.locale;
        match value {
            Value::Text(text) => Resolved::new(value.clone(), text.clone()),
            Value::List(items) => Resolved::new(value.clone(), localize::list(locale, items, "")),
            Value::Number(number) => numeric::plain(number, locale),
        }
    }

    /// Makes of `found` what a function makes of it.
    fn call(&mut self, function: &'w Function, span: &Span, found: &mut Found<'w>) {
        let (mut options, variable) = self.options(&function.options, found);
        let id = options.remove("u:id");
        let asked = options.remove("u:dir");
        let call = Call {
            locale: &self.formatter.locale,
            operand: found.value.as_deref(),
            options,
            variable,
        };
        let answer = function::built_in(&function.name, &call).map_or_else(
            || self.functions.call(&function.name, &call),
            |answer| answer.map_err(ErrorKind::from),
        );
        let mut errors = Vec::new();
        found.id = id;
        found.value = match answer {
            Ok(resolved) => {
                errors.extend(resolved.errors.iter().map(|&kind| ErrorKind::from(kind)));
                found.direction = resolved.direction;
                Some(Rc::new(resolved))
            }
            Err(kind) => {
                errors.push(kind);
                None
            }
        };
        found.directed = true;
        match asked.as_deref() {
            Some("ltr") => found.direction = Some(Direction::Ltr),
            Some("rtl") => found.direction = Some(Direction::Rtl),
            Some("auto") => found.direction = None,
            asked => {
                found.directed = false;
                if !matches!(asked, None | Some("inherit")) {
                    errors.push(ErrorKind::BadOption);
                }
            }
        }
        found
            .errors
            .extend(errors.into_iter().map(|kind| MessageError {
                reason: kind,
                span: span.clone(),
            }));
    }

    /// The options that have a value, and the names of those that have it
    /// from a variable. What is wrong with the others is added to `found`.
    fn options(
        &mut self,
        options: &'w [Setting],
        found: &mut Found<'w>,
    ) -> (Options, BTreeSet<String>) {
        let mut known = Options::new();
        let mut variable = BTreeSet::new();
        for Setting { name, value, span } in options {
            let text = match value {
                Operand::Literal(text) => Some(text.clone()),
                Operand::Variable(other) => {
                    variable.insert(name.clone());
                    let value = self.variable(other, span);
                    found.errors.extend(value.errors);
                    found.from.extend(value.from);
                    value.value.and_then(|value| match &value.value {
                        Value::Text(text) => Some(text.clone()),
                        Value::Number(number) => Some(number.to_string()),
                        Value::List(_) => None,
                    })
                }
            };
            if let Some(text) = text {
                known.insert(name.clone(), text);
            } else {
                found.errors.push(MessageError {
                    reason: ErrorKind::BadOption,
                    span: span.clone(),
                });
            }
        }
        (known, variable)
    }

    /// Adds what was wrong with something that is used, and with the declared
    /// variables it is made of. One that nothing uses may be as wrong as it
    /// likes.
    fn tell(&mut self, found: Found<'w>) {
        self.written.errors.extend(found.errors);
        let mut from = found.from;
        while let Some(name) = from.pop() {
            if let Some(declared) = self.declared.get(name).filter(|_| self.told.insert(name)) {
                self.written.errors.extend(declared.errors.iter().cloned());
                from.extend(&declared.from);
            }
        }
    }

    fn error(&mut self, kind: ErrorKind, span: &Span) {
        let span = span.clone();
        self.written
            .errors
            .push(MessageError { reason: kind, span });
    }
}

/// What is written of an expression that has no value.
fn source(expression: &Expression) -> String {
    match (&expression.operand, &expression.function) {
        (Some(Operand::Literal(text)), _) => {
            format!("|{}|", text.replace('\\', "\\\\").replace('|', "\\|"))
        }
        (Some(Operand::Variable(name)), _) => format!("${name}"),
        (None, function) => {
            let name = function.as_ref().map(|function| function.name.as_str());
            format!(":{}", name.unwrap_or_default())
        }
    }
}

#[cfg(test)]
mod tests;

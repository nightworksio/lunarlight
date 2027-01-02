//! Writing a message.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::rc::Rc;

use lunarlight_locale::Tag;

use crate::function::{self, Call, Direction, Input, MessageFunction, Options, Own, Selection};
use crate::name::normal;
use crate::number::is_number;
use crate::place::Starts;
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
    /// The application's functions, by their names.
    functions: BTreeMap<String, &'f dyn MessageFunction>,
}

impl<'f> Formatter<'f> {
    /// How many bytes of values are written before the rest are left out. A
    /// short message can use a long value very often.
    pub const MOST_BYTES: usize = 1_048_576;

    /// How many times one message calls the application's functions, to
    /// format a value or to select by one: a call past it is not made, and
    /// is an error of its own. No message a translator writes calls them as
    /// often, and a host that is asked each call across a boundary that
    /// cannot call back writes the message once for each one, so the bound
    /// is what keeps a message of [`Message::MOST_BYTES`] from being
    /// written thousands of times.
    pub const MOST_CALLS: usize = 64;

    /// Writes messages of this locale.
    #[must_use]
    pub fn new(locale: Tag) -> Self {
        Self {
            locale,
            isolate: None,
            functions: BTreeMap::new(),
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

    /// The function of the application's that messages call by `name`,
    /// beside those every message can use, in the place of another of that
    /// name. A name is the same name in any form Unicode gives it, as in a
    /// message.
    #[must_use]
    pub fn with(mut self, name: &str, function: &'f dyn MessageFunction) -> Self {
        self.functions.insert(normal(name), function);
        self
    }

    /// Writes `message` with these values.
    ///
    /// There is always an answer. What could not be written has its source in
    /// the place of it, in braces, and what was wrong is in the errors.
    #[must_use]
    pub fn format(&self, message: &Message, arguments: &Arguments) -> Formatted {
        let counted = Counted {
            functions: &self.functions,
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
            starts: &message.starts,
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
        /// Its options, as text.
        options: BTreeMap<String, String>,
    },
    /// The source of a value there is none of, such as `$name`.
    Fallback(String),
}

/// A value, how it is written, and how a variant is chosen by it.
struct Held<'w> {
    /// The value and its options, as the next function is given them.
    input: Input,
    /// How it is written, or the error that stops it being written.
    text: Result<String, FunctionErrorKind>,
    /// How a variant is chosen by it.
    chooser: Chooser<'w>,
}

impl Held<'_> {
    /// A value that is written as `text`, by which nothing can be chosen.
    fn plain(value: Value, text: String) -> Self {
        Self {
            input: Input::new(value),
            text: Ok(text),
            chooser: Chooser::Nothing,
        }
    }
}

/// How a variant is chosen by a value.
enum Chooser<'w> {
    /// Nothing can be chosen by it.
    Nothing,
    /// One of the functions every message can use resolved it: the keys it
    /// matches, best first, and whether it is a number, by which a key that
    /// is neither a number nor a plural category is bad.
    Keys { keys: Vec<String>, number: bool },
    /// The application's function of this name resolved it, and is asked.
    Function(&'w str),
}

/// What an expression is.
#[derive(Default)]
struct Found<'w> {
    /// Nothing, when there is no value.
    value: Option<Rc<Held<'w>>>,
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

/// The application's functions, each call of them counted, to format or to
/// select, and none made once [`Formatter::MOST_CALLS`] were.
struct Counted<'f> {
    functions: &'f BTreeMap<String, &'f dyn MessageFunction>,
    left: Cell<usize>,
}

impl<'f> Counted<'f> {
    /// The application's function of this name, to be called once: a name
    /// it has no function of is unknown, and no call, and each call past
    /// the bound is too many, which is the formatter's to say and no
    /// function's.
    fn function(&self, name: &str) -> Result<&'f dyn MessageFunction, ErrorKind> {
        let function = self.functions.get(name).ok_or(ErrorKind::UnknownFunction)?;
        let left = self.left.get().checked_sub(1);
        self.left.set(left.ok_or(ErrorKind::TooManyCalls)?);
        Ok(*function)
    }

    /// What the application's function of this name makes of `call`.
    fn format(&self, name: &str, call: &Call) -> Result<function::Resolved, ErrorKind> {
        let function = self.function(name)?;
        function.format(call).map_err(ErrorKind::from)
    }

    /// The keys among `keys` that `value` matches, as the application's
    /// function of this name answers.
    fn select(
        &self,
        name: &str,
        value: &Input,
        keys: &[String],
        locale: &Tag,
    ) -> Result<Selection, ErrorKind> {
        let function = self.function(name)?;
        function
            .select(value, keys, locale)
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
    /// Where the lines of the message start, for the place of an error.
    starts: &'w Starts,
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
                    let chosen = self.selectors(&select.selectors, &select.variants);
                    if let Some(variant) = self.choose(&chosen, &select.variants) {
                        self.pattern(&variant.pattern);
                    }
                }
            }
        }
    }

    fn expression(&mut self, expression: &'w Expression) {
        let found = self.resolve(expression);
        match found.value.as_deref().map(|held| &held.text) {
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
        let mut options = BTreeMap::new();
        for setting in &markup.options {
            let text = self
                .option(setting, &mut found)
                .and_then(|input| input.text());
            if let Some(text) = text {
                options.insert(setting.name.clone(), text);
            } else {
                let error = MessageError::new(ErrorKind::BadOption, &setting.span, self.starts);
                found.errors.push(error);
            }
        }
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

    /// What each selector answers of the keys its variants have for it: the
    /// keys it matches, best first, and those it finds bad. A selector
    /// nothing can be chosen by matches none.
    fn selectors(
        &mut self,
        selectors: &'w [Expression],
        variants: &'w [Variant],
    ) -> Vec<Selection> {
        let mut chosen = Vec::new();
        for (at, selector) in selectors.iter().enumerate() {
            let found = self.resolve(selector);
            let value = found.value.clone();
            self.tell(found);
            let answer = match value.as_deref().map(|held| (&held.chooser, &held.input)) {
                Some((Chooser::Keys { keys, number }, _)) => Ok(own(keys, *number, variants, at)),
                Some((Chooser::Function(name), input)) => {
                    let locale = &self.formatter.locale;
                    self.functions
                        .select(name, input, &offered(variants, at), locale)
                }
                Some((Chooser::Nothing, _)) | None => Err(ErrorKind::BadSelector),
            };
            chosen.push(answer.unwrap_or_else(|kind| {
                self.error(kind, &selector.span);
                Selection::default()
            }));
        }
        chosen
    }

    /// The best variant: the one whose first key is the best, then its second.
    fn choose(&mut self, chosen: &[Selection], variants: &'w [Variant]) -> Option<&'w Variant> {
        let mut matching = Vec::new();
        for variant in variants {
            let mut ranks = Vec::new();
            for (selection, key) in chosen.iter().zip(&variant.keys) {
                let Key::Literal(key) = key else {
                    ranks.push(Some(usize::MAX));
                    continue;
                };
                if selection.bad.contains(key) {
                    self.error(ErrorKind::BadVariantKey, &variant.span);
                }
                let matches = &selection.matches;
                ranks.push(matches.iter().position(|matched| matched == key));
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
                value: Some(Rc::new(Held::plain(text.as_str().into(), text.clone()))),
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
        let starts = self.starts;
        let failed = |kind| Found {
            errors: vec![MessageError::new(kind, span, starts)],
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
            let (value, direction) = self.given(value);
            Found {
                direction,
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

    /// A value the message was given, as it is when no function says how,
    /// and which way it is read where that is known.
    fn given(&self, value: &Value) -> (Held<'w>, Option<Direction>) {
        let locale = &self.formatter.locale;
        let text = match value {
            Value::Text(text) => text.clone(),
            Value::List(items) => localize::list(locale, items, ""),
            Value::Number(number) => {
                let plain = numeric::plain(number, locale);
                let held = Held {
                    input: Input::new(plain.value),
                    text: plain.text,
                    chooser: Chooser::Nothing,
                };
                return (held, plain.direction);
            }
        };
        (Held::plain(value.clone(), text), None)
    }

    /// Makes of `found` what a function makes of it.
    fn call(&mut self, function: &'w Function, span: &Span, found: &mut Found<'w>) {
        let (mut options, variable) = self.options(&function.options, found);
        let mut errors = Vec::new();
        // What the message says of a value itself is text, and a value that
        // is none is a bad option.
        let mut said = |name: &str| {
            let text = options.remove(name).map(|input| input.text());
            if matches!(text, Some(None)) {
                errors.push(ErrorKind::BadOption);
            }
            text.flatten()
        };
        let id = said("u:id");
        let asked = said("u:dir");
        let call = Call {
            locale: &self.formatter.locale,
            operand: found.value.as_deref().map(|held| &held.input),
            options,
            variable,
        };
        let name = function.name.as_str();
        let answer = match function::built_in(name, &call) {
            Some(answer) => answer.map_err(ErrorKind::from).map(|own| {
                let Own { resolved, keys } = own;
                let number = matches!(resolved.value, Value::Number(_));
                let chooser = keys.map_or(Chooser::Nothing, |keys| Chooser::Keys { keys, number });
                (resolved, chooser)
            }),
            None => self.functions.format(name, &call).map(|resolved| {
                let selects = resolved.selects;
                let chooser = if selects {
                    Chooser::Function(name)
                } else {
                    Chooser::Nothing
                };
                (resolved, chooser)
            }),
        };
        found.id = id;
        found.value = match answer {
            Ok((resolved, chooser)) => {
                errors.extend(resolved.errors.iter().map(|&kind| ErrorKind::from(kind)));
                found.direction = resolved.direction;
                Some(Rc::new(Held {
                    input: Input {
                        value: resolved.value,
                        options: resolved.options,
                    },
                    text: resolved.text,
                    chooser,
                }))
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
        let starts = self.starts;
        found.errors.extend(
            errors
                .into_iter()
                .map(|kind| MessageError::new(kind, span, starts)),
        );
    }

    /// The options that have a value, each as a function is given an
    /// operand, and the names of those that have it from a variable. An
    /// option of a variable that has no value is a bad option, which is
    /// added to `found` with what is wrong with the variable.
    fn options(
        &mut self,
        options: &'w [Setting],
        found: &mut Found<'w>,
    ) -> (Options, BTreeSet<String>) {
        let mut known = Options::new();
        let mut variable = BTreeSet::new();
        for setting in options {
            if matches!(setting.value, Operand::Variable(_)) {
                variable.insert(setting.name.clone());
            }
            if let Some(input) = self.option(setting, found) {
                known.insert(setting.name.clone(), input);
            } else {
                let error = MessageError::new(ErrorKind::BadOption, &setting.span, self.starts);
                found.errors.push(error);
            }
        }
        (known, variable)
    }

    /// The value of an option, as a function is given an operand, or
    /// nothing where it is a variable that has none. What is wrong with the
    /// variable is added to `found`.
    fn option(&mut self, setting: &'w Setting, found: &mut Found<'w>) -> Option<Input> {
        match &setting.value {
            Operand::Literal(text) => Some(Input::new(Value::Text(text.clone()))),
            Operand::Variable(other) => {
                let value = self.variable(other, &setting.span);
                found.errors.extend(value.errors);
                found.from.extend(value.from);
                value.value.map(|held| held.input.clone())
            }
        }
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
        let error = MessageError::new(kind, span, self.starts);
        self.written.errors.push(error);
    }
}

/// The keys the variants have for the selector at `at`, each once, in the
/// order the message has them: those a selector is asked about.
fn offered(variants: &[Variant], at: usize) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for variant in variants {
        if let Some(Key::Literal(key)) = variant.keys.get(at)
            && !keys.contains(key)
        {
            keys.push(key.clone());
        }
    }
    keys
}

/// What one of the functions every message can use answers of the keys the
/// variants have for the selector at `at`: those it matches, best first,
/// and, by a number, the keys that are neither a number nor a plural
/// category.
fn own(keys: &[String], number: bool, variants: &[Variant], at: usize) -> Selection {
    let bad = offered(variants, at)
        .into_iter()
        .filter(|key| number && !is_number(key) && Category::named(key).is_none());
    Selection {
        matches: keys.to_vec(),
        bad: bad.collect(),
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

//! What functions are given, and what they answer.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_locale::Tag;

#[cfg(feature = "dates")]
use crate::dates;
use crate::name::normal;
use crate::{FunctionErrorKind, Value, localize, numeric};

/// Options by name, each a value as a function is given one.
pub type Options = BTreeMap<String, Input>;

// Which way something is read: `locale`'s, which says it of a language as
// well.
pub(crate) use lunarlight_locale::Direction;

/// One of the functions an application has beside the ones every message
/// can use. A [`Formatter`](crate::Formatter) has each by its name.
///
/// Its name should have a namespace, as in `shop:price`: the names without
/// one are Unicode's, and a function of a name every message can use is
/// never asked.
pub trait MessageFunction {
    /// What the function makes of what it is given, or the kind of error
    /// that stops it.
    ///
    /// # Errors
    ///
    /// One of the five kinds of a [`FunctionErrorKind`], where it cannot
    /// resolve a value at all: the expression is written as its fallback.
    fn format(&self, call: &Call) -> Result<Resolved, FunctionErrorKind>;

    /// The keys among `keys` that `value` matches, best first, and those it
    /// finds bad. It is asked only of a value it resolved and said it
    /// [`selects`](Resolved::selects) by, with the keys the variants have
    /// for it, each once, in the order the message has them, and the
    /// `locale` the message is written for, by whose rules a key such as a
    /// plural category is matched.
    ///
    /// One that never selects need not say how: it has no answer.
    ///
    /// # Errors
    ///
    /// One of the five kinds of a [`FunctionErrorKind`], where it cannot
    /// choose by `value`: no variant is chosen by it but the one that is
    /// there for every value.
    fn select(
        &self,
        value: &Input,
        keys: &[String],
        locale: &Tag,
    ) -> Result<Selection, FunctionErrorKind> {
        let _ = (value, keys, locale);
        Err(FunctionErrorKind::BadSelector)
    }
}

/// A value as a function is given it: the value, and the options the
/// function that resolved it gives the next with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    /// Text, a number or a list.
    pub value: Value,
    /// The options it was resolved with, which another function is given
    /// with it.
    pub options: Options,
}

impl Input {
    /// A value with no options.
    #[must_use]
    pub fn new(value: Value) -> Self {
        Self {
            value,
            options: Options::new(),
        }
    }

    /// The text of a value that can be read as one: text itself, or a number
    /// as MF2 writes it. A list cannot.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        match &self.value {
            Value::Text(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            Value::List(_) => None,
        }
    }
}

impl From<Value> for Input {
    fn from(value: Value) -> Self {
        Self::new(value)
    }
}

/// What a function is given.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Call<'c> {
    /// The locale of the message.
    pub locale: &'c Tag,
    /// The value, if there is one, as the function before this left it.
    pub operand: Option<&'c Input>,
    /// Its options, each resolved as an operand is.
    pub options: Options,
    /// The names of the options that are not written in the message itself
    /// but have the value of a variable.
    pub variable: BTreeSet<String>,
}

/// A value, and what it is as a part of a message.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    /// The value another function is given.
    pub value: Value,
    /// The options another function is given with it.
    pub options: Options,
    /// How it is written, or the error that stops it being written, as for a
    /// value that only selects.
    pub text: Result<String, FunctionErrorKind>,
    /// Which way the text is read, when that is known.
    pub direction: Option<Direction>,
    /// Whether a variant can be chosen by it: the function that resolved it
    /// is then asked to [`select`](MessageFunction::select).
    pub selects: bool,
    /// What is wrong, though there is an answer.
    pub errors: Vec<FunctionErrorKind>,
}

impl Resolved {
    /// A value that is written like this, by which nothing can be chosen.
    #[must_use]
    pub fn new(value: Value, text: String) -> Self {
        Self {
            value,
            options: Options::new(),
            text: Ok(text),
            direction: None,
            selects: false,
            errors: Vec::new(),
        }
    }
}

/// Text alone: a value that is this text, written as itself, by which
/// nothing can be chosen.
impl From<String> for Resolved {
    fn from(text: String) -> Self {
        Self::new(Value::Text(text.clone()), text)
    }
}

/// What a function that selects answers of the keys of the variants.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    /// The keys it matches, best first. A variant whose key matches nothing
    /// is not chosen.
    pub matches: Vec<String>,
    /// The keys it finds bad, as a key that is no number where it chooses
    /// by numbers: each is a `bad_variant_key` error at every variant that
    /// has it.
    pub bad: Vec<String>,
}

/// What one of the functions every message can use answers: the value, and
/// the keys it matches, best first, where a variant can be chosen by it.
///
/// Whether a variant can be chosen by it is told by `keys` alone, so its
/// value's [`selects`](Resolved::selects), which is a caller's function's
/// way of saying so, is left as `false`.
pub(crate) struct Own {
    pub(crate) resolved: Resolved,
    pub(crate) keys: Option<Vec<String>>,
}

impl From<Resolved> for Own {
    fn from(resolved: Resolved) -> Self {
        Self {
            resolved,
            keys: None,
        }
    }
}

/// The options a function is asked for with, and what is wrong with them.
#[derive(Default)]
pub(crate) struct Asked {
    pub(crate) options: Options,
    pub(crate) errors: Vec<FunctionErrorKind>,
}

impl Asked {
    /// An option, when `read` knows its value. Another value, and one that
    /// is no text, is an error, and the option is as if it was not there.
    pub(crate) fn take<T>(&mut self, name: &str, read: impl Fn(&str) -> Option<T>) -> Option<T> {
        let text = self.options.get(name)?.text();
        let value = text.as_deref().and_then(read);
        if value.is_none() {
            self.options.remove(name);
            self.errors.push(FunctionErrorKind::BadOption);
        }
        value
    }
}

/// The text of the option `name`, where it has one.
pub(crate) fn option(options: &Options, name: &str) -> Option<String> {
    options.get(name).and_then(Input::text)
}

/// What the function of this name answers, where it is one every message
/// can use, and nothing where it is the application's to answer.
pub(crate) fn built_in(name: &str, call: &Call) -> Option<Result<Own, FunctionErrorKind>> {
    Some(match name {
        "string" => string(call),
        "number" | "integer" | "offset" | "percent" => numeric::number(name, call),
        "icu:list" => list(call).map(Own::from),
        "date" | "time" | "datetime" => {
            #[cfg(feature = "dates")]
            let written = dates::format(name, call).map(Own::from);
            #[cfg(not(feature = "dates"))]
            let written = Err(FunctionErrorKind::UnsupportedOperation);
            written
        }
        _ => return None,
    })
}

fn list(call: &Call) -> Result<Resolved, FunctionErrorKind> {
    let Some(Value::List(items)) = call.operand.map(|operand| &operand.value) else {
        return Err(FunctionErrorKind::BadOperand);
    };
    let style = option(&call.options, "style").unwrap_or_default();
    let text = localize::list(call.locale, items, &style);
    Ok(Resolved::new(Value::List(items.clone()), text))
}

fn string(call: &Call) -> Result<Own, FunctionErrorKind> {
    let text = call
        .operand
        .and_then(Input::text)
        .ok_or(FunctionErrorKind::BadOperand)?;
    Ok(Own {
        keys: Some(vec![normal(&text)]),
        resolved: Resolved::new(Value::Text(text.clone()), text),
    })
}

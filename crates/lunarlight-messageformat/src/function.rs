//! What functions are given, and what they answer.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_locale::Tag;

#[cfg(feature = "dates")]
use crate::dates;
use crate::name::normal;
use crate::{FunctionErrorKind, Value, localize, numeric};

/// Options by name.
pub type Options = BTreeMap<String, String>;

/// Which way something is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// From left to right.
    Ltr,
    /// From right to left.
    Rtl,
}

/// Functions an application has beside the ones every message can use.
///
/// `()` has none. Their names should have a namespace, as in `shop:price`:
/// the names without one are Unicode's, and one that every message can use
/// is never asked for here.
pub trait Functions {
    /// What the function of this name answers, or nothing when there is none.
    /// What is wrong is a [`FunctionErrorKind`], which cannot say the message
    /// is unreadable or that it calls too often.
    fn call(&self, name: &str, call: &Call) -> Option<Result<Resolved, FunctionErrorKind>>;
}

impl Functions for () {
    fn call(&self, _: &str, _: &Call) -> Option<Result<Resolved, FunctionErrorKind>> {
        None
    }
}

/// What a function is given.
#[derive(Debug, Clone, PartialEq)]
pub struct Call<'c> {
    /// The locale of the message.
    pub locale: &'c Tag,
    /// The value, if there is one, as the function before this left it.
    pub operand: Option<&'c Resolved>,
    /// Its options.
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
    /// How it is written. It is an error for a value that only chooses.
    pub text: Result<String, FunctionErrorKind>,
    /// The keys of the variants it chooses, best first. A value nothing can be
    /// chosen by has none.
    pub chooses: Option<Vec<String>>,
    /// Which way the text is read, when that is known.
    pub direction: Option<Direction>,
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
            chooses: None,
            direction: None,
            errors: Vec::new(),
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
    /// An option, when `read` knows its value. Another value is an error, and
    /// the option is as if it was not there.
    pub(crate) fn take<T>(&mut self, name: &str, read: impl Fn(&str) -> Option<T>) -> Option<T> {
        let value = read(self.options.get(name)?);
        if value.is_none() {
            self.options.remove(name);
            self.errors.push(FunctionErrorKind::BadOption);
        }
        value
    }
}

/// What the function of this name answers, where it is one every message
/// can use, and nothing where it is the application's to answer.
pub(crate) fn built_in(name: &str, call: &Call) -> Option<Result<Resolved, FunctionErrorKind>> {
    Some(match name {
        "string" => string(call),
        "number" | "integer" | "offset" | "percent" => numeric::number(name, call),
        "icu:list" => list(call),
        "date" | "time" | "datetime" => {
            #[cfg(feature = "dates")]
            let written = dates::format(name, call);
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
    let style = call.options.get("style").map_or("", String::as_str);
    let text = localize::list(call.locale, items, style);
    Ok(Resolved::new(Value::List(items.clone()), text))
}

fn string(call: &Call) -> Result<Resolved, FunctionErrorKind> {
    let text = match call.operand.map(|operand| &operand.value) {
        Some(Value::Text(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::List(_)) | None => return Err(FunctionErrorKind::BadOperand),
    };
    Ok(Resolved {
        chooses: Some(vec![normal(&text)]),
        ..Resolved::new(Value::Text(text.clone()), text)
    })
}

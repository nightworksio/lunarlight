//! The values a message is given.

use std::collections::BTreeMap;

use crate::Number;
use crate::name::normal;

/// A value a message is given.
///
/// There is none for a date or a time: those are text, as in
/// `2026-01-02T15:04:06+01:00`.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Text. A function that takes a number takes it when it is one.
    Text(String),
    /// A number.
    Number(Number),
    /// Several texts, which are written as the language lists them.
    List(Vec<String>),
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<i64> for Value {
    fn from(number: i64) -> Self {
        Self::Number(number.into())
    }
}

impl From<Number> for Value {
    fn from(number: Number) -> Self {
        Self::Number(number)
    }
}

impl From<Vec<String>> for Value {
    fn from(texts: Vec<String>) -> Self {
        Self::List(texts)
    }
}

/// The values a message is given, by name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arguments(BTreeMap<String, Value>);

impl Arguments {
    /// No values.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// These values, and this one. It takes the place of another with the same
    /// name.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.0.insert(normal(name), value.into());
        self
    }

    pub(crate) fn get(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }
}

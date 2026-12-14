//! What a span says of itself, each value passed through `redact` as it
//! is set, so that what a span keeps can leave the process.

use std::fmt;

use lunarlight_redact::Redactor;
use serde_json::{Map, Number, Value as Json};

/// The value of an attribute of a span or of the resource that made it,
/// one of the kinds OTLP carries.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// A text.
    Text(String),
    /// `true` or `false`.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A double, which may be one JSON writes no number for.
    Double(f64),
}

impl Value {
    /// The value as the redactor reads it: a double that is no number of
    /// JSON's as its name, which no rule takes for a credential, and which
    /// goes whole under a credential's key as any value does.
    fn json(&self) -> Json {
        match self {
            Self::Text(text) => Json::String(text.clone()),
            Self::Bool(value) => Json::Bool(*value),
            Self::Int(value) => Json::Number(Number::from(*value)),
            Self::Double(value) => Number::from_f64(*value)
                .map_or_else(|| Json::String(unfinite(*value).to_owned()), Json::Number),
        }
    }
}

/// Its kind alone: a value may be what a redactor has not seen yet.
impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text(_) => "Text",
            Self::Bool(_) => "Bool",
            Self::Int(_) => "Int",
            Self::Double(_) => "Double",
        })
    }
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

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<u16> for Value {
    fn from(value: u16) -> Self {
        Self::Int(i64::from(value))
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Double(value)
    }
}

/// The name proto3's JSON writes a double that is no number by: `NaN`,
/// `Infinity` or `-Infinity`.
pub(crate) fn unfinite(value: f64) -> &'static str {
    if value.is_nan() {
        "NaN"
    } else if value.is_sign_negative() {
        "-Infinity"
    } else {
        "Infinity"
    }
}

/// An attribute as a span keeps it: its key, and its value as the redactor
/// left it, no longer than the most a value holds.
#[derive(Clone, PartialEq)]
pub(crate) struct Attribute {
    pub(crate) key: String,
    pub(crate) value: Value,
}

impl Attribute {
    /// The attribute `key` of `value`, passed through `redactor` as the
    /// member of an object, so that the value of a credential's key goes
    /// whole and a credential's shape in any other text is taken out; a
    /// text then cut to its first `most` bytes, at a character's edge.
    ///
    /// A value the redactor leaves as it was is kept as it was given. One
    /// it changes is a text, the one it wrote: a number under a
    /// credential's key is its marker.
    pub(crate) fn redacted(redactor: &Redactor, key: String, value: Value, most: usize) -> Self {
        let given = value.json();
        let mut held = Json::Object(Map::from_iter([(key.clone(), given.clone())]));
        // A value of one member is far less than the most a redactor reads;
        // one it could not read whole would be its marker alone, which is
        // what is kept then.
        redactor.value(&mut held).unwrap_or_default();
        let left = held.get(&key).unwrap_or(&held);
        let value = if *left == given {
            value
        } else {
            Value::Text(
                left.as_str()
                    .map_or_else(|| left.to_string(), str::to_owned),
            )
        };
        let value = match value {
            Value::Text(text) => Value::Text(cut(text, most)),
            other => other,
        };
        Self { key, value }
    }
}

/// Its key, and its value's kind.
impl fmt::Debug for Attribute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {:?}", self.key, self.value)
    }
}

/// `text`, passed through `redactor` and cut to its first `most` bytes, at
/// a character's edge: a span's name and the words of its status.
pub(crate) fn redacted_text(redactor: &Redactor, text: &str, most: usize) -> String {
    cut(redactor.text(text).into_owned(), most)
}

/// `text`, cut to its first `most` bytes at the edge of a character.
fn cut(mut text: String, most: usize) -> String {
    let edge = text.floor_char_boundary(most);
    text.truncate(edge);
    text
}

#[cfg(test)]
mod tests;

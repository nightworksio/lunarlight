//! What a span, a log record or a metric's point says of itself, each value
//! passed through a redactor as it is set, so that what is kept can leave
//! the process.

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use lunarlight_said::Field;
use serde_json::{Map, Number, Value as Json};

use crate::queue::{ATTRIBUTE_BYTES, ITEM_BYTES, RECORD_BYTES};

/// What takes every credential out of what a span, a log record or a
/// metric says before it is kept: a redactor, which knows the
/// application's secrets beside the rules that ship.
///
/// It is a trait so that this crate, which a redactor stands above, names
/// none: `lunarlight-redact`'s `Redactor` is one with its `trace` feature,
/// and nothing here keeps a text that has not passed through one.
pub trait Scrub: Send + Sync {
    /// `text`, with every credential it holds taken out.
    fn text<'t>(&self, text: &'t str) -> Cow<'t, str>;

    /// `value`, with every credential it holds taken out where it stands:
    /// the value of a member whose key names a credential goes whole, and
    /// a credential's shape in any other text is taken out. A value too
    /// large to read whole is left as the marker alone.
    fn value(&self, value: &mut Json);
}

impl<S: Scrub + ?Sized> Scrub for &S {
    fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        (**self).text(text)
    }

    fn value(&self, value: &mut Json) {
        (**self).value(value);
    }
}

impl<S: Scrub + ?Sized> Scrub for Box<S> {
    fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        (**self).text(text)
    }

    fn value(&self, value: &mut Json) {
        (**self).value(value);
    }
}

impl<S: Scrub + ?Sized> Scrub for Arc<S> {
    fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        (**self).text(text)
    }

    fn value(&self, value: &mut Json) {
        (**self).value(value);
    }
}

/// The value of an attribute of a span, a log record, a metric's point or
/// the resource that made it, one of the kinds OTLP carries.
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
    /// A list of values of one kind.
    List(List),
}

/// The values of a list, all of one kind, as OpenTelemetry has a
/// homogeneous array: a list of several kinds cannot be written.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub enum List {
    /// Texts.
    Text(Vec<String>),
    /// `true` and `false`.
    Bool(Vec<bool>),
    /// Whole numbers.
    Int(Vec<i64>),
    /// Doubles.
    Double(Vec<f64>),
}

impl List {
    /// Each value of the list, in order.
    #[must_use]
    pub fn values(&self) -> Vec<Value> {
        match self {
            Self::Text(texts) => texts.iter().cloned().map(Value::Text).collect(),
            Self::Bool(flags) => flags.iter().copied().map(Value::Bool).collect(),
            Self::Int(wholes) => wholes.iter().copied().map(Value::Int).collect(),
            Self::Double(doubles) => doubles.iter().copied().map(Value::Double).collect(),
        }
    }

    /// How many values the list holds.
    const fn len(&self) -> usize {
        match self {
            Self::Text(texts) => texts.len(),
            Self::Bool(flags) => flags.len(),
            Self::Int(wholes) => wholes.len(),
            Self::Double(doubles) => doubles.len(),
        }
    }

    /// How many of its first values take `most` bytes together, as
    /// [`Value::cut`] counts them.
    fn fitting(&self, most: usize) -> usize {
        let Self::Text(texts) = self else {
            return self.len().min(most / 8);
        };
        let mut room = most;
        let fits = texts.iter().take_while(|text| {
            let left = room.checked_sub(text.len().saturating_add(1));
            room = left.unwrap_or_default();
            left.is_some()
        });
        fits.count()
    }

    /// Its first `count` values.
    fn first(mut self, count: usize) -> Self {
        match &mut self {
            Self::Text(texts) => texts.truncate(count),
            Self::Bool(flags) => flags.truncate(count),
            Self::Int(wholes) => wholes.truncate(count),
            Self::Double(doubles) => doubles.truncate(count),
        }
        self
    }
}

/// Its kind and how many values it holds: one may be what a redactor has
/// not seen yet.
impl fmt::Debug for List {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self {
            Self::Text(_) => "Text",
            Self::Bool(_) => "Bool",
            Self::Int(_) => "Int",
            Self::Double(_) => "Double",
        };
        write!(f, "{kind}[{}]", self.len())
    }
}

impl Value {
    /// The value as text: a text as it is, `true` or `false`, a whole
    /// number's digits, and a double as JSON writes it, or `NaN`,
    /// `Infinity` or `-Infinity`, as proto3's JSON names one that is no
    /// number; and a list as a JSON array of its values, a text and such a
    /// name quoted. A crate outside this one writes every value through it,
    /// where a match would need an arm for a kind it cannot know.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Bool(value) => value.to_string(),
            Self::Int(value) => value.to_string(),
            Self::Double(value) => {
                lunarlight_json::number(*value).unwrap_or_else(|| unfinite(*value).to_owned())
            }
            Self::List(list) => {
                let values: Vec<String> = list.values().iter().map(Self::json).collect();
                format!("[{}]", values.join(","))
            }
        }
    }

    /// The value as JSON writes it: as [`Value::text`] has it, a text, and
    /// the name of a double that is no number, quoted.
    #[must_use]
    pub fn json(&self) -> String {
        match self {
            Self::Text(text) => lunarlight_json::quoted(text),
            Self::Double(value) if !value.is_finite() => lunarlight_json::quoted(unfinite(*value)),
            other => other.text(),
        }
    }

    /// Whether the value is kept whole where a value is kept to `most`
    /// bytes, as [`Value::cut`] keeps it.
    #[must_use]
    pub fn fits(&self, most: usize) -> bool {
        match self {
            Self::Text(text) => text.len() <= most,
            Self::List(list) => list.fitting(most) == list.len(),
            _ => true,
        }
    }

    /// The value, kept to `most` bytes: a text's first, at a character's
    /// edge, and the first values of a list that take as many together,
    /// each whole, a text its bytes and one more, so that empty ones count
    /// too, and any other value eight. Any other value is as it was.
    #[must_use]
    pub fn cut(self, most: usize) -> Self {
        match self {
            Self::Text(text) => Self::Text(cut(text, most)),
            Self::List(list) => {
                let fitting = list.fitting(most);
                Self::List(list.first(fitting))
            }
            other => other,
        }
    }

    /// The value as the redactor reads it: a double that is no number of
    /// JSON's as its name, which no rule takes for a credential, and which
    /// goes whole under a credential's key as any value does.
    fn handed(&self) -> Json {
        match self {
            Self::Text(text) => Json::String(text.clone()),
            Self::Bool(value) => Json::Bool(*value),
            Self::Int(value) => Json::Number(Number::from(*value)),
            Self::Double(value) => Number::from_f64(*value)
                .map_or_else(|| Json::String(unfinite(*value).to_owned()), Json::Number),
            Self::List(list) => list.values().iter().map(Self::handed).collect(),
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
            Self::List(_) => "List",
        })
    }
}

/// A field of what an error said, as `lunarlight_said::Said::fields`
/// answers it, so that a span and a log record carry the id and the public
/// arguments of an error beside its words: a text, a whole number, or a
/// list of texts.
impl From<Field> for Value {
    fn from(field: Field) -> Self {
        match field {
            Field::Text(text) => Self::Text(text),
            Field::Whole(number) => Self::Int(number),
            Field::Texts(texts) => Self::List(List::Text(texts)),
        }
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

impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Self::Int(i64::from(value))
    }
}

impl From<u32> for Value {
    fn from(value: u32) -> Self {
        Self::Int(i64::from(value))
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

impl From<List> for Value {
    fn from(list: List) -> Self {
        Self::List(list)
    }
}

impl From<Vec<String>> for Value {
    fn from(texts: Vec<String>) -> Self {
        Self::List(List::Text(texts))
    }
}

impl From<Vec<bool>> for Value {
    fn from(flags: Vec<bool>) -> Self {
        Self::List(List::Bool(flags))
    }
}

impl From<Vec<i64>> for Value {
    fn from(wholes: Vec<i64>) -> Self {
        Self::List(List::Int(wholes))
    }
}

impl From<Vec<f64>> for Value {
    fn from(doubles: Vec<f64>) -> Self {
        Self::List(List::Double(doubles))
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

/// An attribute as it is kept: its key, and its value as the redactor left
/// it, no longer than the most a value holds.
///
/// There is no way to make one but through a redactor, so every attribute
/// a record holds has passed through one.
#[derive(Clone, PartialEq)]
pub struct Attribute {
    key: String,
    value: Value,
}

impl Attribute {
    /// The attribute `key` of `value`, passed through `scrub` as the member
    /// of an object, so that the value of a credential's key goes whole and
    /// a credential's shape in any other text is taken out; a text then cut
    /// to its first `most` bytes, at a character's edge, and a list to its
    /// first values that take `most` bytes together, each whole: a text its
    /// bytes and one more, any other value eight.
    ///
    /// A value the redactor leaves as it was is kept as it was given. One
    /// it changes is a text, the one it wrote: a number under a
    /// credential's key is its marker. A list it changes to one of texts
    /// alone stays a list.
    #[must_use]
    pub fn scrubbed(
        scrub: &(impl Scrub + ?Sized),
        key: impl Into<String>,
        value: impl Into<Value>,
        most: usize,
    ) -> Self {
        let (key, value) = (key.into(), value.into());
        let given = value.handed();
        let mut held = Json::Object(Map::from_iter([(key.clone(), given.clone())]));
        // A value of one member is far less than the most a redactor reads;
        // one it could not read whole would be its marker alone, which is
        // what is kept then.
        scrub.value(&mut held);
        let left = held.get(&key).unwrap_or(&held);
        let value = if *left == given {
            value
        } else if let Some(texts) = texts(left) {
            Value::from(texts)
        } else {
            Value::Text(
                left.as_str()
                    .map_or_else(|| left.to_string(), str::to_owned),
            )
        };
        Self {
            key,
            value: value.cut(most),
        }
    }

    /// Its key.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Its value, as the redactor left it.
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.value
    }

    /// How many bytes it counts for in a queue: its key, what texts its
    /// value holds, and a fixed number for itself and each value of a list.
    fn weight(&self) -> usize {
        let value = match &self.value {
            Value::Text(text) => text.len(),
            Value::List(list) => {
                let texts = if let List::Text(texts) = list {
                    texts.iter().map(String::len).sum()
                } else {
                    0
                };
                list.len().saturating_mul(ITEM_BYTES).saturating_add(texts)
            }
            Value::Bool(_) | Value::Int(_) | Value::Double(_) => 0,
        };
        ATTRIBUTE_BYTES
            .saturating_add(self.key.len())
            .saturating_add(value)
    }
}

/// How many bytes a record of `texts` and `attributes` counts for in a queue.
pub(crate) fn weight<'t>(
    texts: impl IntoIterator<Item = &'t str>,
    attributes: &[Attribute],
) -> usize {
    let texts: usize = texts.into_iter().map(str::len).sum();
    let attributes: usize = attributes.iter().map(Attribute::weight).sum();
    RECORD_BYTES
        .saturating_add(texts)
        .saturating_add(attributes)
}

/// Its key, and its value's kind.
impl fmt::Debug for Attribute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {:?}", self.key, self.value)
    }
}

/// The texts of `value`, where it is a list of nothing else.
fn texts(value: &Json) -> Option<Vec<String>> {
    let text = |value: &Json| value.as_str().map(str::to_owned);
    value.as_array()?.iter().map(text).collect()
}

/// `text`, passed through `scrub` and cut to its first `most` bytes, at a
/// character's edge: a span's name, the words of its status and a log
/// record's body.
pub(crate) fn scrubbed_text(scrub: &(impl Scrub + ?Sized), text: &str, most: usize) -> String {
    cut(scrub.text(text).into_owned(), most)
}

/// Each of `told`, passed through `scrub` as [`Attribute::scrubbed`] says,
/// at most `most` of them, each key once, its last value kept; and how
/// many more there were, which are counted and not kept.
pub(crate) fn scrubbed_all(
    scrub: &(impl Scrub + ?Sized),
    told: impl IntoIterator<Item = (String, Value)>,
    most: usize,
    most_value: usize,
) -> (Vec<Attribute>, u32) {
    let mut kept: Vec<Attribute> = Vec::new();
    let mut dropped = 0_u32;
    for (key, value) in told {
        set(
            &mut kept,
            &mut dropped,
            Attribute::scrubbed(scrub, key, value, most_value),
            most,
        );
    }
    (kept, dropped)
}

/// `attribute` set among `kept`, in place of the value its key held, or
/// counted in `dropped` where `kept` holds `most` already.
pub(crate) fn set(kept: &mut Vec<Attribute>, dropped: &mut u32, attribute: Attribute, most: usize) {
    let room = kept.len() < most;
    match kept.iter_mut().find(|held| held.key == attribute.key) {
        Some(held) => *held = attribute,
        None if room => kept.push(attribute),
        None => *dropped = dropped.saturating_add(1),
    }
}

/// `text`, cut to its first `most` bytes at the edge of a character.
fn cut(mut text: String, most: usize) -> String {
    let edge = text.floor_char_boundary(most);
    text.truncate(edge);
    text
}

#[cfg(test)]
mod tests;

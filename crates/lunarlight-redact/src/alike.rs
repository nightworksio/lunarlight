//! Whether a recorded body holds what was taken again, where a service makes
//! some values afresh on every run.
//!
//! A recording is compared with what the same request answers later. An id
//! the service minted, or the moment it answered, differs every time, and a
//! test that compares them as text fails every time. So such a value is held
//! to its shape alone: a UUID stands for any UUID, a moment for any moment.
//! The same holds inside a string that holds JSON, which a service writes
//! where it stores a document of its own.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt;
use std::sync::LazyLock;

use lunarlight_http::idempotency::is_uuid;
use lunarlight_ident::real_date;
use lunarlight_json::strict::{Mark, unique};
use lunarlight_json::{Limits, Pointer};
use lunarlight_secret::REDACTED;
use serde_json::{Map, Number, Value};

use crate::error::RuleError;
use crate::redactor::Redactor;

/// Which values are held to their shape alone.
///
/// The default holds a UUID, 32 hexadecimal digits and an RFC 3339 moment to
/// their shapes, which are the values a service most often makes afresh.
/// [`Alike::exact`] holds every value to itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alike {
    uuids: bool,
    /// The lengths of the runs of hexadecimal digits that are held to their
    /// shape.
    hex: BTreeSet<usize>,
    moments: bool,
}

impl Default for Alike {
    fn default() -> Self {
        Self::exact().uuids().hex(32).moments()
    }
}

/// A shape a value a service makes afresh takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Uuid,
    Hex(usize),
    Moment,
}

impl Alike {
    /// Every value held to itself.
    #[must_use]
    pub fn exact() -> Self {
        Self {
            uuids: false,
            hex: BTreeSet::new(),
            moments: false,
        }
    }

    /// A UUID, hyphenated, held to its shape: 8, 4, 4, 4 and 12 hexadecimal
    /// digits of either case, of any version.
    #[must_use]
    pub fn uuids(mut self) -> Self {
        self.uuids = true;
        self
    }

    /// A text of `digits` hexadecimal digits of either case held to its
    /// shape. A run of another length is another shape.
    #[must_use]
    pub fn hex(mut self, digits: usize) -> Self {
        self.hex.insert(digits);
        self
    }

    /// A moment as RFC 3339 writes one held to its shape: a date, `T`, a
    /// time to the second with a fraction or none, and `Z` or an offset,
    /// whichever offset it is at.
    #[must_use]
    pub fn moments(mut self) -> Self {
        self.moments = true;
        self
    }

    /// Where `taken` first differs from `held`, or nothing where they are
    /// alike.
    ///
    /// They are alike where each value is the same, but for a text of a shape
    /// in both, and a text that holds a JSON list or object in both whose
    /// documents are alike. A number is the same number however it is
    /// written: `1` and `1.0` are alike. An object's members are compared in
    /// the order of their names, by their bytes of UTF-8, and a list's items
    /// in their order, so the first difference is the same in every
    /// language.
    ///
    /// A value is read with a stack of its own, however deep it is.
    #[must_use]
    pub fn difference(&self, held: &Value, taken: &Value) -> Option<Difference> {
        self.first(held, taken)
            .map(|pointers| Difference { pointers })
    }

    /// The pointers of the first difference.
    fn first(&self, held: &Value, taken: &Value) -> Option<Vec<String>> {
        let mut places = Places::default();
        let mut unread = vec![Step::Compare(held, taken, Places::ROOT)];
        while let Some(step) = unread.pop() {
            let (held, taken, at) = match step {
                Step::Compare(held, taken, at) => (held, taken, at),
                Step::Differs(at) => return Some(vec![places.pointer(at)]),
            };
            match (held, taken) {
                (Value::String(held), Value::String(taken)) => match self.texts(held, taken) {
                    Texts::Alike => {}
                    Texts::Differ => return Some(vec![places.pointer(at)]),
                    Texts::Within(mut inner) => {
                        inner.insert(0, places.pointer(at));
                        return Some(inner);
                    }
                },
                (Value::Array(held), Value::Array(taken)) => {
                    if held.len() != taken.len() {
                        let first = held.len().min(taken.len());
                        unread.push(Step::Differs(places.add(at, first.to_string())));
                    }
                    let items = held.iter().zip(taken).enumerate().rev();
                    for (index, (one, other)) in items {
                        unread.push(Step::Compare(one, other, places.add(at, index.to_string())));
                    }
                }
                (Value::Object(held), Value::Object(taken)) => {
                    for name in names(held, taken).into_iter().rev() {
                        let place = places.add(at, name.to_owned());
                        unread.push(match (held.get(name), taken.get(name)) {
                            (Some(one), Some(other)) => Step::Compare(one, other, place),
                            _ => Step::Differs(place),
                        });
                    }
                }
                (Value::Number(held), Value::Number(taken)) => {
                    if !same_number(held, taken) {
                        return Some(vec![places.pointer(at)]);
                    }
                }
                (held, taken) => {
                    if held != taken {
                        return Some(vec![places.pointer(at)]);
                    }
                }
            }
        }
        None
    }

    /// How two texts compare.
    fn texts(&self, held: &str, taken: &str) -> Texts {
        if held == taken
            || self
                .shape(held)
                .is_some_and(|shape| self.shape(taken) == Some(shape))
        {
            return Texts::Alike;
        }
        match (documented(held), documented(taken)) {
            (Some(held), Some(taken)) => self
                .first(&held, &taken)
                .map_or(Texts::Alike, Texts::Within),
            _ => Texts::Differ,
        }
    }

    /// The shape `text` takes, where it is one held to its shape.
    fn shape(&self, text: &str) -> Option<Shape> {
        if self.uuids && is_uuid(text) {
            Some(Shape::Uuid)
        } else if self.hex.contains(&text.len())
            && text.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            Some(Shape::Hex(text.len()))
        } else if self.moments && moment(text.as_bytes()) {
            Some(Shape::Moment)
        } else {
            None
        }
    }
}

/// Where two values first differ, as JSON Pointers (RFC 6901).
///
/// The first points into the values. Where the difference is inside a text
/// that holds JSON in both, the next points into that document, and so on.
/// It says where and never what, so it can be shown wherever the values
/// cannot. A map may be keyed by the very token it is about, so each key the
/// rules that ship would change, read as a text, is written as the marker
/// `[REDACTED]` in its pointers, and so in its `Debug` and its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pointers: Vec<String>,
}

impl Difference {
    /// Where in the values: the text that holds a document, where the
    /// difference is inside one.
    #[must_use]
    pub fn pointer(&self) -> &str {
        self.pointers.first().map_or("", String::as_str)
    }

    /// Each pointer, the first into the values and each next one into the
    /// document the text at the one before holds.
    #[must_use]
    pub fn pointers(&self) -> &[String] {
        &self.pointers
    }
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A difference has a pointer at least: the first says where in the
        // values, and each next one where in the JSON the one before holds.
        self.pointers
            .iter()
            .enumerate()
            .try_for_each(|(at, pointer)| {
                if at == 0 {
                    write!(f, "the values differ at \"{pointer}\"")
                } else {
                    write!(f, ", in the JSON it holds at \"{pointer}\"")
                }
            })
    }
}

/// A comparison still to be made, or a difference found while the values
/// before it were still to be compared.
enum Step<'v> {
    Compare(&'v Value, &'v Value, usize),
    Differs(usize),
}

/// How two texts compare.
enum Texts {
    Alike,
    Differ,
    /// Both hold JSON, which differs at these pointers.
    Within(Vec<String>),
}

/// The places a walk has reached, each by the place it is in and its own
/// token: a pointer is written only for the one place that differs.
#[derive(Default)]
struct Places(Vec<(usize, String)>);

impl Places {
    /// The place of the whole value, which has no token.
    const ROOT: usize = usize::MAX;

    /// The place `token` in the place `at`.
    fn add(&mut self, at: usize, token: String) -> usize {
        self.0.push((at, token));
        self.0.len().saturating_sub(1)
    }

    /// The JSON Pointer of the place `at`, as `lunarlight-json` writes one,
    /// each key the rules that ship would change written as the marker.
    fn pointer(&self, mut at: usize) -> String {
        let mut tokens = Vec::new();
        while let Some((within, token)) = self.0.get(at) {
            tokens.push(token.as_str());
            at = *within;
        }
        tokens
            .iter()
            .rev()
            .fold(Pointer::root(), |pointer, token| {
                pointer.child(withheld(token))
            })
            .to_string()
    }
}

/// The redactor of the rules that ship, made the first time a difference is
/// found and once for the whole process.
static STANDARD: LazyLock<Result<Redactor, RuleError>> =
    LazyLock::new(|| Redactor::builder().build());

/// `key`, or the marker where the rules that ship change it as a text. A
/// redactor that could not be made keeps no key.
fn withheld(key: &str) -> &str {
    let kept = STANDARD
        .as_ref()
        .is_ok_and(|standard| standard.text(key) == key);
    if kept { key } else { REDACTED }
}

/// The names of both objects, once each, in the order of their bytes.
fn names<'m>(held: &'m Map<String, Value>, taken: &'m Map<String, Value>) -> BTreeSet<&'m str> {
    held.keys()
        .chain(taken.keys())
        .map(String::as_str)
        .collect()
}

/// Whether two numbers are the same number, however each is written.
fn same_number(held: &Number, taken: &Number) -> bool {
    if held.is_f64() || taken.is_f64() {
        // Equal as numbers, so that `-0.0` is `0`, as every language has it.
        let (held, taken) = (held.as_f64(), taken.as_f64());
        held.partial_cmp(&taken) == Some(Ordering::Equal)
    } else {
        held == taken
    }
}

/// The JSON list or object `text` holds, where it holds one.
///
/// A service wrote it, so it is read as the json crate reads a stranger's
/// text: with each key of an object once. Of two members with one key some
/// readers keep the first and others the last, so a text that has one says
/// two things, and is held to be no document. Its bytes are what the
/// recording already holds, so no more of them are bounded.
fn documented(text: &str) -> Option<Value> {
    unique::<Value>(text, Limits::new().bytes(usize::MAX), Mark::Refused)
        .ok()
        .filter(|value| value.is_array() || value.is_object())
}

/// Whether `text` is an RFC 3339 `date-time`, a day that is in the calendar
/// and a time that is on the clock, a leap second included.
fn moment(text: &[u8]) -> bool {
    let [
        y1,
        y2,
        y3,
        y4,
        b'-',
        m1,
        m2,
        b'-',
        d1,
        d2,
        t,
        h1,
        h2,
        b':',
        i1,
        i2,
        b':',
        s1,
        s2,
        rest @ ..,
    ] = text
    else {
        return false;
    };
    let number = |digits: &[u8]| -> Option<u32> {
        digits.iter().try_fold(0_u32, |number, digit| {
            Some(
                number
                    .saturating_mul(10)
                    .saturating_add(char::from(*digit).to_digit(10)?),
            )
        })
    };
    let date = (
        number(&[*y1, *y2, *y3, *y4]),
        number(&[*m1, *m2]),
        number(&[*d1, *d2]),
    );
    let (Some(year), Some(month), Some(day)) = date else {
        return false;
    };
    let time = (
        number(&[*h1, *h2]),
        number(&[*i1, *i2]),
        number(&[*s1, *s2]),
    );
    let (Some(hour), Some(minute), Some(second)) = time else {
        return false;
    };
    let rest = match rest {
        [b'.', fraction @ ..] => {
            let digits = fraction
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
            if digits == 0 {
                return false;
            }
            fraction.get(digits..).unwrap_or_default()
        }
        rest => rest,
    };
    let offset = match rest {
        [b'Z' | b'z'] => true,
        [b'+' | b'-', h1, h2, b':', m1, m2] => {
            number(&[*h1, *h2]).is_some_and(|hour| hour < 24)
                && number(&[*m1, *m2]).is_some_and(|minute| minute < 60)
        }
        _ => false,
    };
    offset
        && matches!(t, b'T' | b't')
        && real_date(year, month, day)
        && hour < 24
        && minute < 60
        && second <= 60
}

#[cfg(test)]
mod tests;

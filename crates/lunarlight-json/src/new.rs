//! A value a caller writes into a document, or as JSON text of its own.

use std::borrow::Cow;
use std::fmt;
use std::hash::{Hash, Hasher};

use crate::style::Style;
use crate::{Error, Indent, Kind, LineEnd, scan};

/// A value to write into a document, in the document's own style, or on
/// its own as compact JSON with [`compact`](Self::compact).
///
/// A number is given as it is to be spelled, so that `1.50` is written as
/// `1.50`, and is made by [`New::number`], which refuses it unless JSON
/// spells numbers so, or from an integer: what is written for it is one
/// number and nothing more. An array or object is laid out as the document
/// lays out its own.
#[derive(Clone, PartialEq, Eq)]
pub enum New<'v> {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number, as it is to be written: `-0`, `12`, `1.50`, `6.02e23`.
    /// [`New::number`] makes one, or `New::from` an integer.
    Number(Number<'v>),
    /// A string, as it reads: it is escaped as the document escapes.
    String(&'v str),
    /// An array of these.
    Array(Vec<New<'v>>),
    /// An object of these, its members in this order. A key given twice is
    /// written twice.
    Object(Vec<(&'v str, New<'v>)>),
    /// A value written as JSON already, such as one read from another
    /// document or written canonically, put in as it is: its layout and its
    /// escapes are its own.
    ///
    /// It is unchecked where it is made. An edit reads it first, and
    /// refuses it unless it is one JSON value and nothing around it; but
    /// [`compact`](New::compact) and [`indented`](New::indented) write it
    /// as it is given, so a writer that takes one from a stranger reads it
    /// with [`parse`](crate::parse) first.
    Raw(&'v str),
}

impl New<'_> {
    /// The kind's name, as its `Debug` writes it.
    const fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::Array(_) => "array",
            Self::Object(_) => "object",
            Self::Raw(_) => "raw",
        }
    }
}

impl fmt::Debug for New<'_> {
    /// The kind alone, and not what the value says: it may be a credential
    /// on its way into a file.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind())
    }
}

impl<'v> From<&'v str> for New<'v> {
    fn from(text: &'v str) -> Self {
        Self::String(text)
    }
}

impl From<bool> for New<'_> {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl<'v> New<'v> {
    /// `written`, a number as it is to be written: `-0`, `12`, `1.50`,
    /// `6.02e23`, kept as it is spelled.
    ///
    /// ```
    /// use lunarlight_json::{Kind, New};
    ///
    /// let price = New::Object(vec![("price", New::number("1.50")?), ("count", New::from(3_u8))]);
    /// assert_eq!(price.compact(), r#"{"price":1.50,"count":3}"#);
    /// let members = New::number(r#"1,"method":"drop""#).unwrap_err();
    /// assert_eq!(members.reason(), Kind::Spelling);
    /// # Ok::<(), lunarlight_json::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Spelling`] where JSON does not spell a number so: a number
    /// taken as text from a queue, a database or another protocol is then
    /// never written as more than one value, or as members of their own.
    pub fn number(written: &'v str) -> Result<Self, Error> {
        Number::checked(written).map(Self::Number)
    }

    /// An array of the strings `texts`, in their order: a list of names,
    /// addresses or aliases, which every document that lists them writes
    /// the same way.
    ///
    /// ```
    /// use lunarlight_json::New;
    ///
    /// let names = ["a".to_owned(), "b\"".to_owned()];
    /// assert_eq!(New::strings(&names).compact(), r#"["a","b\""]"#);
    /// ```
    #[must_use]
    pub fn strings<S: AsRef<str>>(texts: &'v [S]) -> Self {
        Self::Array(
            texts
                .iter()
                .map(|text| Self::String(text.as_ref()))
                .collect(),
        )
    }
}

impl New<'_> {
    /// The value written as compact JSON, as `JSON.stringify` writes it: on
    /// one line with no space, the members of an object in the order they
    /// are given, and strings escaped as [`quoted`](crate::quoted) escapes
    /// them. A document written so is the same bytes in every language,
    /// which a hash, a signature or a shared vector needs.
    ///
    /// A number is written as it was spelled when it was made, which was
    /// read then. A raw value is written as it is given, unread: a writer
    /// that takes one from a stranger reads it with [`parse`](crate::parse)
    /// first.
    ///
    /// ```
    /// use lunarlight_json::New;
    ///
    /// let value = New::Object(vec![
    ///     ("b", New::Array(vec![New::from("x\n"), New::from(1_u8)])),
    ///     ("a", New::Raw("{\"c\": null}")),
    /// ]);
    /// assert_eq!(value.compact(), r#"{"b":["x\n",1],"a":{"c": null}}"#);
    /// ```
    #[must_use]
    pub fn compact(&self) -> String {
        let mut out = String::new();
        self.compact_onto(&mut out);
        out
    }

    /// The value as [`compact`](Self::compact) writes it, onto `out`.
    pub(crate) fn compact_onto(&self, out: &mut String) {
        Style::compact().spell(self, "", out);
    }

    /// The value laid out over lines, as most tools write a JSON file,
    /// `JSON.stringify(value, null, 2)` writes it, and `serde_json`'s
    /// `to_string_pretty`: each member and element on a line of its own,
    /// ended by `line_end` and indented by `indent` for each level, `": "`
    /// after each key, `[]` and `{}` for an array and an object with
    /// nothing in them, and strings escaped as [`quoted`](crate::quoted)
    /// escapes them. A file written so is the same bytes in every language,
    /// and reads as its author would have written it.
    ///
    /// No line end follows the value. A number and a raw value are written
    /// as [`compact`](Self::compact) writes them.
    ///
    /// ```
    /// use lunarlight_json::{Indent, LineEnd, New};
    ///
    /// let value = New::Object(vec![
    ///     ("a", New::Array(vec![New::from("x\n"), New::from(1_u8)])),
    ///     ("b", New::Array(vec![])),
    /// ]);
    /// assert_eq!(
    ///     value.indented(Indent::default(), LineEnd::Lf),
    ///     "{\n  \"a\": [\n    \"x\\n\",\n    1\n  ],\n  \"b\": []\n}"
    /// );
    /// ```
    #[must_use]
    pub fn indented(&self, indent: Indent, line_end: LineEnd) -> String {
        let style = Style::indented(indent, line_end);
        let mut out = String::new();
        style.spell(self, style.lead(), &mut out);
        out
    }
}

/// How deep a value nests, and the raw values in it, each with how deep it
/// is. Its numbers need no measure: each was read as it was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Measure<'v> {
    /// How many arrays and objects are within each other in it.
    pub(crate) depth: usize,
    /// Each raw value in it, and how many arrays and objects of it are
    /// around that value, which the raw value's own nesting adds to.
    pub(crate) raw: Vec<(&'v str, usize)>,
}

impl<'v> New<'v> {
    /// How deep it nests, and the raw values in it.
    ///
    /// The value is the caller's, and may nest as deep as it likes, so it
    /// is walked with a list of what is left rather than a call for each
    /// level.
    pub(crate) fn measure(&self) -> Measure<'v> {
        let mut measure = Measure {
            depth: 0,
            raw: Vec::new(),
        };
        let mut pending = vec![(self, 0_usize)];
        while let Some((value, depth)) = pending.pop() {
            match value {
                Self::Raw(text) => measure.raw.push((text, depth)),
                Self::Array(items) => {
                    measure.depth = measure.depth.max(depth.saturating_add(1));
                    pending.extend(items.iter().map(|item| (item, depth.saturating_add(1))));
                }
                Self::Object(members) => {
                    measure.depth = measure.depth.max(depth.saturating_add(1));
                    pending.extend(
                        members
                            .iter()
                            .map(|(_, value)| (value, depth.saturating_add(1))),
                    );
                }
                Self::Null | Self::Bool(_) | Self::Number(_) | Self::String(_) => {}
            }
        }
        measure
    }
}

/// A number of a [`New`] or of an [`Id`](crate::rpc::Id), spelled as JSON
/// spells one.
///
/// [`New::number`] and [`Id::number`](crate::rpc::Id::number) make one of a
/// spelling, which they read first, and `From` makes one of an integer,
/// which JSON spells as Rust writes it. Nothing else makes one, so a number
/// written into a document or an envelope is one number and nothing more:
/// no text a caller was handed as a number adds members of its own.
///
/// Two are equal where they are written alike: `7` made of the text `"7"`
/// is the one made of the integer 7, and `7.0` is another number, as the
/// texts that write them are.
#[derive(Clone, Copy)]
pub struct Number<'v>(Spelled<'v>);

/// How a [`Number`] was made.
#[derive(Clone, Copy)]
enum Spelled<'v> {
    /// As a text, read as JSON spells a number.
    Written(&'v str),
    /// As an integer, which is always one.
    Whole(i128),
    /// As a count of something, which is always one.
    Count(usize),
}

impl<'v> Number<'v> {
    /// `written`, where JSON spells a number so.
    pub(crate) fn checked(written: &'v str) -> Result<Self, Error> {
        if scan::is_number(written) {
            Ok(Self(Spelled::Written(written)))
        } else {
            Err(Error::new(Kind::Spelling, written, 0))
        }
    }

    /// A number a reader read, which JSON spelled so already.
    pub(crate) const fn read(written: &'v str) -> Self {
        Self(Spelled::Written(written))
    }

    /// The number as it is written.
    #[must_use]
    pub fn written(&self) -> Cow<'v, str> {
        match self.0 {
            Spelled::Written(written) => Cow::Borrowed(written),
            Spelled::Whole(whole) => Cow::Owned(whole.to_string()),
            Spelled::Count(count) => Cow::Owned(count.to_string()),
        }
    }
}

impl PartialEq for Number<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.written() == other.written()
    }
}

impl Eq for Number<'_> {}

/// By what it writes, as it is compared.
impl Hash for Number<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.written().hash(state);
    }
}

impl fmt::Debug for Number<'_> {
    /// How many bytes it writes, and not what: an id read is another
    /// system's words, and an amount may be what a caller keeps to itself.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Number")
            .field("bytes", &self.written().len())
            .finish_non_exhaustive()
    }
}

/// The integers a number is made of, each of which JSON spells as Rust
/// writes it, and the values that are one of them.
macro_rules! whole {
    ($($integer:ty),+) => {$(
        impl From<$integer> for Number<'_> {
            fn from(whole: $integer) -> Self {
                Self(Spelled::Whole(i128::from(whole)))
            }
        }

        impl From<$integer> for New<'_> {
            fn from(whole: $integer) -> Self {
                Self::Number(Number::from(whole))
            }
        }
    )+};
}

whole!(i8, i16, i32, i64, u8, u16, u32, u64);

impl From<i128> for Number<'_> {
    fn from(whole: i128) -> Self {
        Self(Spelled::Whole(whole))
    }
}

impl From<i128> for New<'_> {
    fn from(whole: i128) -> Self {
        Self::Number(Number::from(whole))
    }
}

impl From<usize> for Number<'_> {
    fn from(count: usize) -> Self {
        Self(Spelled::Count(count))
    }
}

impl From<usize> for New<'_> {
    fn from(count: usize) -> Self {
        Self::Number(Number::from(count))
    }
}

#[cfg(test)]
mod tests;

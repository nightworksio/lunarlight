//! A value a caller writes into a document, or as JSON text of its own.

use std::fmt;

use crate::style::Style;
use crate::{Indent, LineEnd, scan};

/// A value to write into a document, in the document's own style, or on
/// its own as compact JSON with [`compact`](Self::compact).
///
/// A number is given as it is to be spelled, so that `1.50` is written as
/// `1.50`, and is refused unless JSON spells numbers so. An array or object
/// is laid out as the document lays out its own.
#[derive(Clone, PartialEq, Eq)]
pub enum New<'v> {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number, as it is to be written: `-0`, `12`, `1.50`, `6.02e23`.
    Number(&'v str),
    /// A string, as it reads: it is escaped as the document escapes.
    String(&'v str),
    /// An array of these.
    Array(Vec<New<'v>>),
    /// An object of these, its members in this order. A key given twice is
    /// written twice.
    Object(Vec<(&'v str, New<'v>)>),
    /// A value written as JSON already, such as one read from another
    /// document or written canonically, put in as it is: its layout and its
    /// escapes are its own. An edit reads it first, and refuses it unless
    /// it is one JSON value and nothing around it.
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
    /// A number and a raw value are written as they are given, unread: a
    /// writer that takes either from a stranger reads what it gets with
    /// [`parse`](crate::parse) first.
    ///
    /// ```
    /// use lunarlight_json::New;
    ///
    /// let value = New::Object(vec![
    ///     ("b", New::Array(vec![New::from("x\n"), New::Number("1")])),
    ///     ("a", New::Raw("{\"c\": null}")),
    /// ]);
    /// assert_eq!(value.compact(), r#"{"b":["x\n",1],"a":{"c": null}}"#);
    /// ```
    #[must_use]
    pub fn compact(&self) -> String {
        let mut out = String::new();
        Style::compact().spell(self, "", &mut out);
        out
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
    /// as they are given, unread, as [`compact`](Self::compact) writes
    /// them.
    ///
    /// ```
    /// use lunarlight_json::{Indent, LineEnd, New};
    ///
    /// let value = New::Object(vec![
    ///     ("a", New::Array(vec![New::from("x\n"), New::Number("1")])),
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

/// How deep a value nests, whether each of its numbers is spelled as JSON
/// spells one, and the raw values in it, each with how deep it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Measure<'v> {
    /// How many arrays and objects are within each other in it.
    pub(crate) depth: usize,
    /// Whether every number in it is spelled as JSON spells one.
    pub(crate) spelled: bool,
    /// Each raw value in it, and how many arrays and objects of it are
    /// around that value, which the raw value's own nesting adds to.
    pub(crate) raw: Vec<(&'v str, usize)>,
}

impl<'v> New<'v> {
    /// How deep it nests, whether its numbers are spelled well, and the
    /// raw values in it.
    ///
    /// The value is the caller's, and may nest as deep as it likes, so it
    /// is walked with a list of what is left rather than a call for each
    /// level.
    pub(crate) fn measure(&self) -> Measure<'v> {
        let mut measure = Measure {
            depth: 0,
            spelled: true,
            raw: Vec::new(),
        };
        let mut pending = vec![(self, 0_usize)];
        while let Some((value, depth)) = pending.pop() {
            match value {
                Self::Number(number) => measure.spelled &= scan::is_number(number),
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
                Self::Null | Self::Bool(_) | Self::String(_) => {}
            }
        }
        measure
    }
}

#[cfg(test)]
mod tests;

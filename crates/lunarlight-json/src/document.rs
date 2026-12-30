//! A document read into a tree that knows where each of its values is
//! written.
//!
//! The values are held in one list, in the order they start in the text,
//! and each knows the value it is in by its place in that list. So the tree
//! is let go of as a list is, without a call for each level, and walking it
//! in the order it is written is walking the list.

use std::fmt;
use std::ops::Range;
use std::time::Duration;

use lunarlight_units::time::{self, Unit};

use crate::Limits;
use crate::scan::Said;
use crate::style::Style;

/// One value as it is held: where it is, what holds it, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Slot {
    /// Its bytes, from its first to its last.
    pub(crate) span: Range<usize>,
    /// The array or object it is in.
    pub(crate) parent: Option<usize>,
    /// Its place among the members or elements of its parent.
    pub(crate) index: usize,
    /// Its key, when it is a member's value.
    pub(crate) key: Option<KeySlot>,
    /// Where the space before it, or before its key, begins: just after the
    /// `[`, `{` or `,` before it. The document's own value has the space
    /// from the start of the text, after a byte order mark.
    pub(crate) gap: usize,
    /// Whether a later member of its object has the same key.
    pub(crate) shadowed: bool,
    pub(crate) what: What,
}

impl Slot {
    /// Where its member or element starts: at its key, if it has one.
    pub(crate) fn start(&self) -> usize {
        self.key
            .as_ref()
            .map_or(self.span.start, |key| key.span.start)
    }
}

/// A member's key as it is held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeySlot {
    /// Its bytes, with the quotes.
    pub(crate) span: Range<usize>,
    /// What it says, as a place in the document's list of strings.
    pub(crate) name: usize,
}

/// What a value is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum What {
    Null,
    Bool(bool),
    Number,
    /// What it says, as a place in the document's list of strings.
    String(usize),
    /// Its members, as a range of the document's list of children.
    Object(Range<usize>),
    /// Its elements, in the same way.
    Array(Range<usize>),
}

impl What {
    /// The kind's name, as [`Node`]'s `Debug` writes it.
    const fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Number => "number",
            Self::String(_) => "string",
            Self::Object(_) => "object",
            Self::Array(_) => "array",
        }
    }
}

/// A JSON text read into a tree that knows where every value and every key
/// is written, and what each string says.
///
/// It borrows the text. Edits are planned against it, as
/// [`Edits`](crate::Edits) that a caller applies to the same text.
#[derive(Clone, PartialEq, Eq)]
pub struct Document<'t> {
    pub(crate) text: &'t str,
    pub(crate) nodes: Vec<Slot>,
    pub(crate) children: Vec<usize>,
    /// What each string and key says, built where it has an escape, and
    /// then wiped when the document is let go of.
    pub(crate) strings: Vec<Said<'t>>,
    /// Each member whose key an earlier member of its object has, with the
    /// nearest such earlier member.
    pub(crate) duplicates: Vec<(usize, usize)>,
    pub(crate) style: Style<'t>,
    pub(crate) limits: Limits,
}

impl<'t> Document<'t> {
    /// The text it was read from.
    #[must_use]
    pub const fn text(&self) -> &'t str {
        self.text
    }

    /// The value that is the whole document.
    #[must_use]
    pub fn root(&self) -> Node<'_> {
        self.node(0).unwrap_or(Node {
            document: self,
            index: 0,
            slot: &EMPTY,
        })
    }

    /// The value `path` names, if there is one. Of two members with one
    /// key, the path names the last, as the readers that keep one do.
    #[must_use]
    pub fn find(&self, path: &[Step<'_>]) -> Option<Node<'_>> {
        path.iter()
            .try_fold(self.root(), |node, step| node.get(*step))
    }

    /// Every value, in the order each starts in the text: the document's
    /// own first, and a member's value after the value of the member before
    /// it and everything in that.
    pub fn nodes(&self) -> impl Iterator<Item = Node<'_>> {
        (0..self.nodes.len()).filter_map(|index| self.node(index))
    }

    /// Each member whose key an earlier member of its object has, as the
    /// value of that earlier member and its own, in the order the later
    /// ones are written. A reader that keeps one of the two keeps the later,
    /// and [`Node::is_shadowed`] says which are hidden so.
    pub fn duplicates(&self) -> impl Iterator<Item = (Node<'_>, Node<'_>)> {
        self.duplicates
            .iter()
            .filter_map(|(earlier, later)| Some((self.node(*earlier)?, self.node(*later)?)))
    }

    /// `text` written as a JSON string the way this document writes its
    /// strings, with the quotes: escaping what the document escapes, such
    /// as every character beyond ASCII, or `/`.
    #[must_use]
    pub fn quote(&self, text: &str) -> String {
        self.style.quote(text)
    }

    /// The value at `index` of the list.
    pub(crate) fn node(&self, index: usize) -> Option<Node<'_>> {
        let slot = self.nodes.get(index)?;
        Some(Node {
            document: self,
            index,
            slot,
        })
    }

    /// What the string at `index` of the list of strings says.
    pub(crate) fn string(&self, index: usize) -> &str {
        self.strings.get(index).map_or("", |said| said)
    }

    /// The bytes of `range`.
    pub(crate) fn slice(&self, range: Range<usize>) -> &'t str {
        self.text.get(range).unwrap_or_default()
    }

    /// The children of the array or object at `slot`.
    pub(crate) fn children_of(&self, slot: &Slot) -> &[usize] {
        match &slot.what {
            What::Object(range) | What::Array(range) => {
                self.children.get(range.clone()).unwrap_or_default()
            }
            What::Null | What::Bool(_) | What::Number | What::String(_) => &[],
        }
    }
}

impl fmt::Debug for Document<'_> {
    /// How long it is and how many values it has, and not what they say: a
    /// document may hold a credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document")
            .field("bytes", &self.text.len())
            .field("values", &self.nodes.len())
            .finish_non_exhaustive()
    }
}

/// The root of a document whose list is empty, which no document read is:
/// a `null` in no bytes.
pub(crate) static EMPTY: Slot = Slot {
    span: 0..0,
    parent: None,
    index: 0,
    key: None,
    gap: 0,
    shadowed: false,
    what: What::Null,
};

/// One step of a path: a key of an object, or an index of an array.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step<'p> {
    /// The member of an object with this key, as it reads once its escapes
    /// are read.
    Key(&'p str),
    /// The element of an array at this index, counted from zero.
    Index(usize),
}

impl<'p> From<&'p str> for Step<'p> {
    fn from(key: &'p str) -> Self {
        Self::Key(key)
    }
}

impl From<usize> for Step<'_> {
    fn from(index: usize) -> Self {
        Self::Index(index)
    }
}

/// One value of a document, where it is and what it is.
#[derive(Clone, Copy)]
pub struct Node<'a> {
    document: &'a Document<'a>,
    index: usize,
    slot: &'a Slot,
}

impl<'a> Node<'a> {
    /// Its bytes, from its first to its last: from the quote that opens a
    /// string to the one that closes it, from `{` to `}`.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.slot.span.clone()
    }

    /// Its bytes as they are written.
    #[must_use]
    pub fn raw(&self) -> &'a str {
        self.document.slice(self.span())
    }

    /// What it is, and what it says.
    #[must_use]
    pub fn value(&self) -> Value<'a> {
        match &self.slot.what {
            What::Null => Value::Null,
            What::Bool(value) => Value::Bool(*value),
            What::Number => Value::Number(self.raw()),
            What::String(index) => Value::String(self.document.string(*index)),
            What::Object(_) => Value::Object(Object { node: *self }),
            What::Array(_) => Value::Array(Array { node: *self }),
        }
    }

    /// What a string says, once its escapes are read, or `None` for any
    /// other value.
    #[must_use]
    pub fn as_str(&self) -> Option<&'a str> {
        match self.value() {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    /// A whole number from 0 to 2⁶⁴ − 1, as JSON writes one, digits alone,
    /// or `None` for any other value: a number with a sign, a fraction or
    /// an exponent, or one past 2⁶⁴ − 1, is none.
    ///
    /// An id or a count a service sends is such a number, and read through
    /// a double it would be another above 2⁵³.
    #[must_use]
    pub fn as_u64(&self) -> Option<u64> {
        match self.value() {
            // JSON writes no `+` before a number, the one thing besides
            // digits the parse of a whole number takes.
            Value::Number(written) => written.parse().ok(),
            _ => None,
        }
    }

    /// Its key, when it is the value of a member of an object.
    #[must_use]
    pub fn key(&self) -> Option<Key<'a>> {
        let key = self.slot.key.as_ref()?;
        Some(Key {
            span: key.span.clone(),
            raw: self.document.slice(key.span.clone()),
            name: self.document.string(key.name),
        })
    }

    /// What its key says, when it is the value of a member of an object,
    /// and nothing, `""`, for an item of an array or the document's own
    /// value: the name a member is looked up by.
    #[must_use]
    pub fn name(&self) -> &'a str {
        self.key().map_or("", |key| key.name())
    }

    /// Whether a later member of its object has the same key, so that a
    /// reader that keeps one of the two never sees this one.
    #[must_use]
    pub const fn is_shadowed(&self) -> bool {
        self.slot.shadowed
    }

    /// The array or object it is in, or `None` for the document's own
    /// value.
    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        self.document.node(self.slot.parent?)
    }

    /// Its place among the members of its object or the elements of its
    /// array, counted from zero. The document's own value is at zero.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.slot.index
    }

    /// How many arrays and objects it is in.
    #[must_use]
    pub fn depth(&self) -> usize {
        std::iter::successors(self.parent(), Node::parent).count()
    }

    /// The path that leads to it from the document's own value: a key for
    /// each object it is in and an index for each array.
    ///
    /// A path names the last of two members with one key, so the path of
    /// one that [is shadowed](Self::is_shadowed) names the other.
    #[must_use]
    pub fn path(&self) -> Vec<Step<'a>> {
        let mut path: Vec<Step<'a>> = std::iter::successors(Some(*self), Node::parent)
            .filter_map(|node| {
                node.slot.parent?;
                Some(match node.key() {
                    Some(key) => Step::Key(key.name),
                    None => Step::Index(node.index()),
                })
            })
            .collect();
        path.reverse();
        path
    }

    /// The span of time a number counts in `unit`, as a service names a
    /// wait in a body: Discord's `retry_after` in seconds, Matrix's
    /// `retry_after_ms` in milliseconds. Nothing for any other value, a
    /// number of more than `units`' `MOST_DECIMAL_BYTES`, one below
    /// nothing, or one longer than a [`Duration`] holds.
    ///
    /// The number is read as it is written, in decimal, and not through a
    /// double, as `units` reads a number of a [`Unit`] in decimal: `2500.5`
    /// milliseconds is 2.5005 seconds exactly, and `1e3` milliseconds a
    /// second, in every language that reads it so, and a header's wait and
    /// a body's are read alike. A part of a nanosecond is taken as a whole
    /// one, so that a wait is never shorter than it asks. Zero, `-0` among
    /// its spellings, is no time at all.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use lunarlight_json::{Options, Step, Unit, parse};
    ///
    /// let body = parse(r#"{"retry_after_ms": 2500.5}"#, &Options::new())?;
    /// let wait = body.find(&[Step::Key("retry_after_ms")]).expect("it is there");
    /// assert_eq!(wait.duration(Unit::Millisecond), Some(Duration::from_micros(2_500_500)));
    /// assert_eq!(wait.duration(Unit::Second), Some(Duration::from_millis(2_500_500)));
    /// # Ok::<(), lunarlight_json::Error>(())
    /// ```
    #[must_use]
    pub fn duration(&self, unit: Unit) -> Option<Duration> {
        match self.value() {
            Value::Number(number) => time::decimal(number, unit),
            _ => None,
        }
    }

    /// The value one `step` further: the last member of an object with
    /// that key, or the element of an array at that index.
    #[must_use]
    pub fn get(&self, step: Step<'_>) -> Option<Self> {
        match (step, self.value()) {
            (Step::Key(key), Value::Object(object)) => object.get(key),
            (Step::Index(index), Value::Array(array)) => array.get(index),
            _ => None,
        }
    }

    /// The members of an object, or the elements of an array, in the order
    /// they are written. A scalar has none.
    pub fn children(&self) -> impl Iterator<Item = Self> + use<'a> {
        let document = self.document;
        document
            .children_of(self.slot)
            .iter()
            .filter_map(move |index| document.node(*index))
    }

    /// The document it is a value of.
    pub(crate) const fn document(&self) -> &'a Document<'a> {
        self.document
    }
}

impl fmt::Debug for Node<'_> {
    /// Which kind of value it is and its bytes' range, and not what it
    /// says: a document may hold a credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("kind", &self.slot.what.kind())
            .field("span", &self.slot.span)
            .finish()
    }
}

impl PartialEq for Node<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.document, other.document) && self.index == other.index
    }
}

impl Eq for Node<'_> {}

/// What a value is, and what it says.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Value<'a> {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number, as it is written: `1.50` stays `1.50`, and `1e999` is not
    /// read as infinity. A caller reads it as the number type it needs.
    Number(&'a str),
    /// A string, as it reads once its escapes are read.
    String(&'a str),
    /// An array.
    Array(Array<'a>),
    /// An object.
    Object(Object<'a>),
}

impl Value<'_> {
    /// The kind's name, as its `Debug` writes it.
    const fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::Array(_) => "array",
            Self::Object(_) => "object",
        }
    }
}

impl fmt::Debug for Value<'_> {
    /// The kind alone, and not what the value says: a string of a token
    /// response is the token.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind())
    }
}

/// An object, with its members in the order they are written, every member
/// that repeats a key among them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Object<'a> {
    node: Node<'a>,
}

impl<'a> Object<'a> {
    /// Its members' values, in the order they are written. Each knows its
    /// [key](Node::key).
    pub fn members(&self) -> impl Iterator<Item = Node<'a>> + use<'a> {
        self.node.children()
    }

    /// The value of the last member with `key`, which is the one a reader
    /// that keeps one of them keeps.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<Node<'a>> {
        self.members()
            .filter(|member| member.key().is_some_and(|found| found.name == key))
            .last()
    }

    /// How many members it has, those with a repeated key among them.
    #[must_use]
    pub fn len(&self) -> usize {
        self.node.document.children_of(self.node.slot).len()
    }

    /// Whether it has no member.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The object as a value of its document.
    #[must_use]
    pub const fn node(&self) -> Node<'a> {
        self.node
    }
}

impl fmt::Debug for Object<'_> {
    /// How many members it has, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Object")
            .field("members", &self.len())
            .finish()
    }
}

/// An array, with its elements in the order they are written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Array<'a> {
    node: Node<'a>,
}

impl<'a> Array<'a> {
    /// Its elements, in the order they are written.
    pub fn items(&self) -> impl Iterator<Item = Node<'a>> + use<'a> {
        self.node.children()
    }

    /// The element at `index`, counted from zero.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<Node<'a>> {
        let children = self.node.document.children_of(self.node.slot);
        self.node.document.node(*children.get(index)?)
    }

    /// How many elements it has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.node.document.children_of(self.node.slot).len()
    }

    /// Whether it has no element.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The array as a value of its document.
    #[must_use]
    pub const fn node(&self) -> Node<'a> {
        self.node
    }
}

impl fmt::Debug for Array<'_> {
    /// How many elements it has, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Array").field("items", &self.len()).finish()
    }
}

/// The key of a member, where it is written and what it says.
#[derive(Clone, PartialEq, Eq)]
pub struct Key<'a> {
    span: Range<usize>,
    raw: &'a str,
    name: &'a str,
}

impl<'a> Key<'a> {
    /// Its bytes, from the quote that opens it to the one that closes it.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// Its bytes as they are written, with the quotes and the escapes.
    #[must_use]
    pub const fn raw(&self) -> &'a str {
        self.raw
    }

    /// What it says, once its escapes are read.
    #[must_use]
    pub const fn name(&self) -> &'a str {
        self.name
    }
}

impl fmt::Debug for Key<'_> {
    /// Where it is written, and not what it says: an object may be keyed
    /// by a token.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Key").field("span", &self.span).finish()
    }
}

#[cfg(test)]
mod tests;

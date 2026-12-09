//! A document that was read: its values, each where it is written.

use std::fmt;
use std::ops::Range;

use crate::read::{own, properties};

/// One YAML document, read.
///
/// Its values are one list, in the order they start in the text, and a
/// sequence or a mapping names the ones it holds. An alias is no value of
/// its own: where one is written, the sequence or mapping holds the value
/// the alias names, the same one its anchor is on. So a document takes the
/// memory its text does however its aliases multiply, and nothing makes a
/// call for each level to read it or to let go of it.
#[derive(Clone)]
pub struct Document {
    pub(crate) nodes: Vec<Stored>,
    pub(crate) items: Vec<usize>,
    pub(crate) members: Vec<Member>,
    /// For each member, in the range its mapping has in `members`, the
    /// place within the mapping of a member, the members in the order of
    /// their keys: so a key is found by halving.
    pub(crate) sorted: Vec<usize>,
    pub(crate) root: usize,
}

/// A value as a document keeps it: where it starts, and what it is.
#[derive(Clone)]
pub(crate) struct Stored {
    pub(crate) at: usize,
    pub(crate) held: Held,
    /// The tag a scalar is written with, as it is written, where the
    /// options take tags.
    pub(crate) tag: Option<Box<str>>,
}

/// What a value is, with a collection as the range of its items or members.
#[derive(Clone)]
pub(crate) enum Held {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    /// Text, how it is written, and whether it has an anchor, which fit
    /// beside it at no cost.
    String(Box<str>, Style, bool),
    Sequence(Range<usize>),
    Mapping(Range<usize>),
}

/// A member of a mapping: its key, where the key starts, and its value.
#[derive(Clone)]
pub(crate) struct Member {
    pub(crate) name: Box<str>,
    pub(crate) at: usize,
    pub(crate) value: usize,
}

/// A null in no bytes: what a value the list does not have reads as. No
/// document that was read names such a value.
static ABSENT: Stored = Stored {
    at: 0,
    held: Held::Null,
    tag: None,
};

impl Document {
    /// The document's own value.
    #[must_use]
    pub const fn root(&self) -> Node<'_> {
        Node {
            document: self,
            id: self.root,
        }
    }

    /// How many values are written in the document. An alias writes none,
    /// and neither does a key.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the document has no value, which no document that was read
    /// is: one that says nothing is a null.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn stored(&self, id: usize) -> &Stored {
        self.nodes.get(id).unwrap_or(&ABSENT)
    }
}

impl fmt::Debug for Document {
    /// How many values it has, and not what they say: a document may hold
    /// a credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document")
            .field("values", &self.nodes.len())
            .finish_non_exhaustive()
    }
}

/// A value of a document.
#[derive(Clone, Copy)]
pub struct Node<'d> {
    document: &'d Document,
    id: usize,
}

impl<'d> Node<'d> {
    /// What the value is.
    #[must_use]
    pub fn value(self) -> Value<'d> {
        let document = self.document;
        match &document.stored(self.id).held {
            Held::Null => Value::Null,
            Held::Bool(value) => Value::Bool(*value),
            Held::Integer(value) => Value::Integer(*value),
            Held::Float(value) => Value::Float(*value),
            Held::String(text, ..) => Value::String(text),
            Held::Sequence(range) => Value::Sequence(Sequence {
                document,
                items: document.items.get(range.clone()).unwrap_or_default(),
            }),
            Held::Mapping(range) => Value::Mapping(Mapping {
                document,
                members: document.members.get(range.clone()).unwrap_or_default(),
                sorted: document.sorted.get(range.clone()).unwrap_or_default(),
            }),
        }
    }

    /// Where the value starts, in bytes from the start of the text: at its
    /// anchor where it has one, at its quote or its block mark, and for a
    /// block collection where its first item or key is marked. A value
    /// written as nothing at all is at the `:` it follows, or where the
    /// text goes on after its `-`. A value an alias names is where its
    /// anchor is, wherever the alias is. `lunarlight-lines` turns the byte
    /// into a line and a column.
    #[must_use]
    pub fn at(self) -> usize {
        self.document.stored(self.id).at
    }

    /// Where the value's own text starts in `text`, the text the document
    /// was read from: at its quote or its block mark, past its anchor, its
    /// tag and the white space and comments that may stand between them
    /// and it. A text value written as nothing after its properties, as
    /// `a: !secret` is with tags taken, is where a new one would be
    /// written, after them. Any other value is at [`Node::at`].
    ///
    /// The document keeps no text, so a reader that shows where a value
    /// is written, past what only labels it, hands the text back.
    #[must_use]
    pub fn text_at(self, text: &str) -> usize {
        let stored = self.document.stored(self.id);
        match &stored.held {
            // Only its own properties: what follows a value written as
            // nothing may be the next key's. Such a value is text only by
            // its tag, as a plain scalar of nothing reads as a null, so it
            // has one, and its anchor where it has one.
            Held::String(said, Style::Plain, anchored) if said.is_empty() => {
                properties(
                    text,
                    stored.at,
                    1_usize.saturating_add(usize::from(*anchored)),
                )
                .1
            }
            Held::String(..) => own(text, stored.at),
            _ => stored.at,
        }
    }

    /// How a text value is written: plainly, in quotes or as a block. None
    /// for a value that is no text, which is written plainly, or is a
    /// collection.
    #[must_use]
    pub fn style(self) -> Option<Style> {
        match &self.document.stored(self.id).held {
            Held::String(_, style, _) => Some(*style),
            _ => None,
        }
    }

    /// The tag the value is written with, as it is written: `!secret`,
    /// `!!str`, `!<tag:example.com,2026:x>`. Only a scalar has one, and
    /// only where [`Options::tags`](crate::Options::tags) takes tags; such
    /// a scalar is text, whatever its tag says.
    #[must_use]
    pub fn tag(self) -> Option<&'d str> {
        self.document.stored(self.id).tag.as_deref()
    }

    /// Whether the value is a null.
    #[must_use]
    pub fn is_null(self) -> bool {
        matches!(self.value(), Value::Null)
    }

    /// The boolean, where the value is one.
    #[must_use]
    pub fn as_bool(self) -> Option<bool> {
        match self.value() {
            Value::Bool(value) => Some(value),
            _ => None,
        }
    }

    /// The integer, where the value is one. A float is none, whatever it
    /// says: `1.0` is not `1`.
    #[must_use]
    pub fn as_i64(self) -> Option<i64> {
        match self.value() {
            Value::Integer(value) => Some(value),
            _ => None,
        }
    }

    /// The float, where the value is one. An integer is none.
    #[must_use]
    pub fn as_f64(self) -> Option<f64> {
        match self.value() {
            Value::Float(value) => Some(value),
            _ => None,
        }
    }

    /// The text, where the value is text. A number or a boolean is none:
    /// what should be text whatever it says is written in quotes.
    #[must_use]
    pub fn as_str(self) -> Option<&'d str> {
        match self.value() {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    /// The value of the key `name`, where this is a mapping that has it.
    #[must_use]
    pub fn get(self, name: &str) -> Option<Node<'d>> {
        match self.value() {
            Value::Mapping(mapping) => mapping.get(name),
            _ => None,
        }
    }

    /// The item at `index`, from 0, where this is a sequence that has it.
    #[must_use]
    pub fn item(self, index: usize) -> Option<Node<'d>> {
        match self.value() {
            Value::Sequence(sequence) => sequence.get(index),
            _ => None,
        }
    }
}

impl fmt::Debug for Node<'_> {
    /// Which kind of value it is and where it starts, and not what it
    /// says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("kind", &self.value().kind())
            .field("at", &self.at())
            .finish()
    }
}

/// How a text value is written, so that a program that shows it, or writes
/// a new one in its place, can say so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Style {
    /// Without quotes.
    Plain,
    /// Between `'`.
    Single,
    /// Between `"`.
    Double,
    /// A block that keeps its line ends, after `|`.
    Literal,
    /// A block that folds its lines, after `>`.
    Folded,
}

impl Style {
    /// The style `saphyr-parser` reads a scalar in.
    pub(crate) const fn of(style: saphyr_parser::ScalarStyle) -> Self {
        match style {
            saphyr_parser::ScalarStyle::Plain => Self::Plain,
            saphyr_parser::ScalarStyle::SingleQuoted => Self::Single,
            saphyr_parser::ScalarStyle::DoubleQuoted => Self::Double,
            saphyr_parser::ScalarStyle::Literal => Self::Literal,
            saphyr_parser::ScalarStyle::Folded => Self::Folded,
        }
    }
}

/// What a value is.
///
/// A scalar written without quotes is what the core schema of YAML 1.2
/// says it is; one written in quotes or as a block is text.
#[derive(Clone, Copy)]
pub enum Value<'d> {
    /// `null`, `~`, or a value written as nothing at all.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// An integer, in decimal, `0o` octal or `0x` hexadecimal.
    Integer(i64),
    /// A float: digits with a point or an exponent, an infinity, or not a
    /// number.
    Float(f64),
    /// Text.
    String(&'d str),
    /// A sequence of values.
    Sequence(Sequence<'d>),
    /// A mapping of keys to values.
    Mapping(Mapping<'d>),
}

impl Value<'_> {
    /// The kind's name: `null`, `bool`, `integer`, `float`, `string`,
    /// `sequence` or `mapping`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "bool",
            Self::Integer(_) => "integer",
            Self::Float(_) => "float",
            Self::String(_) => "string",
            Self::Sequence(_) => "sequence",
            Self::Mapping(_) => "mapping",
        }
    }
}

impl fmt::Debug for Value<'_> {
    /// The kind alone, and not what the value says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind())
    }
}

/// The items of a sequence.
#[derive(Clone, Copy)]
pub struct Sequence<'d> {
    document: &'d Document,
    items: &'d [usize],
}

impl<'d> Sequence<'d> {
    /// How many items it has.
    #[must_use]
    pub const fn len(self) -> usize {
        self.items.len()
    }

    /// Whether it has no item.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.items.is_empty()
    }

    /// The item at `index`, from 0.
    #[must_use]
    pub fn get(self, index: usize) -> Option<Node<'d>> {
        let document = self.document;
        self.items.get(index).map(|&id| Node { document, id })
    }

    /// Every item, in the order they are written.
    pub fn items(self) -> impl ExactSizeIterator<Item = Node<'d>> + DoubleEndedIterator {
        let document = self.document;
        self.items.iter().map(move |&id| Node { document, id })
    }
}

impl fmt::Debug for Sequence<'_> {
    /// How many items it has, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sequence")
            .field("items", &self.items.len())
            .finish()
    }
}

/// The members of a mapping.
#[derive(Clone, Copy)]
pub struct Mapping<'d> {
    document: &'d Document,
    members: &'d [Member],
    /// The place of each member, in the order of their keys.
    sorted: &'d [usize],
}

impl<'d> Mapping<'d> {
    /// How many members it has.
    #[must_use]
    pub const fn len(self) -> usize {
        self.members.len()
    }

    /// Whether it has no member.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.members.is_empty()
    }

    /// The value of the key `name`. No mapping has a key twice, so there
    /// is one at most. It is found by halving the keys in their order, so
    /// asking a large mapping for each of its keys takes no time that grows
    /// with the square of them.
    #[must_use]
    pub fn get(self, name: &str) -> Option<Node<'d>> {
        let members = self.members;
        let found = self
            .sorted
            .binary_search_by(|&place| {
                members
                    .get(place)
                    .map(|member| &*member.name)
                    .cmp(&Some(name))
            })
            .ok()?;
        let member = self
            .sorted
            .get(found)
            .and_then(|&place| members.get(place))?;
        Some(Node {
            document: self.document,
            id: member.value,
        })
    }

    /// Every member, in the order they are written: its key and its value.
    pub fn members(
        self,
    ) -> impl ExactSizeIterator<Item = (Key<'d>, Node<'d>)> + DoubleEndedIterator {
        let document = self.document;
        self.members.iter().map(move |member| {
            let key = Key {
                name: &member.name,
                at: member.at,
            };
            let value = Node {
                document,
                id: member.value,
            };
            (key, value)
        })
    }
}

impl fmt::Debug for Mapping<'_> {
    /// How many members it has, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mapping")
            .field("members", &self.members.len())
            .finish()
    }
}

/// A key of a mapping.
///
/// A key is text: what its scalar says, whether or not it is written in
/// quotes. `1`, `true` and `~` are the keys `"1"`, `"true"` and `"~"`, and
/// a key written as nothing at all is the empty one. Two keys are the same
/// key when they say the same text.
#[derive(Clone, Copy)]
pub struct Key<'d> {
    name: &'d str,
    at: usize,
}

impl<'d> Key<'d> {
    /// What the key says.
    #[must_use]
    pub const fn name(self) -> &'d str {
        self.name
    }

    /// Where the key starts, in bytes from the start of the text.
    #[must_use]
    pub const fn at(self) -> usize {
        self.at
    }
}

impl fmt::Debug for Key<'_> {
    /// Where it starts, and not what it says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Key").field("at", &self.at).finish()
    }
}

#[cfg(test)]
mod tests;

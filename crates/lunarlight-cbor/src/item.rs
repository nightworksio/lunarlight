//! An item read, and what it holds.

use std::fmt;

/// A CBOR integer: from −2⁶⁴ to 2⁶⁴ − 1, as major types 0 and 1 write
/// them, which no one integer type of Rust's below 128 bits holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Integer {
    negative: bool,
    magnitude: u64,
}

impl Integer {
    /// The integer major type 0 writes as `argument`: itself.
    pub(crate) const fn unsigned(argument: u64) -> Self {
        Self {
            negative: false,
            magnitude: argument,
        }
    }

    /// The integer major type 1 writes as `argument`: −1 − `argument`.
    pub(crate) const fn negative(argument: u64) -> Self {
        Self {
            negative: true,
            magnitude: argument,
        }
    }

    /// Whether it is below zero.
    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.negative
    }

    /// The integer, where an `i64` holds it, as every label and algorithm
    /// of COSE is held.
    #[must_use]
    pub fn to_i64(self) -> Option<i64> {
        let magnitude = i64::try_from(self.magnitude).ok()?;
        if self.negative {
            // −1 − a magnitude of at most i64::MAX is at least i64::MIN.
            (-1_i64).checked_sub(magnitude)
        } else {
            Some(magnitude)
        }
    }

    /// The integer, which an `i128` always holds.
    #[must_use]
    pub fn to_i128(self) -> i128 {
        let magnitude = i128::from(self.magnitude);
        if self.negative {
            // −1 − at most 2⁶⁴ − 1 is far inside an i128, so this never
            // saturates.
            (-1_i128).saturating_sub(magnitude)
        } else {
            magnitude
        }
    }
}

/// The integer in decimal, with a `-` before one below zero.
impl fmt::Display for Integer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_i128())
    }
}

/// What a node holds, as the walk reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape<'a> {
    Integer(Integer),
    Bytes(&'a [u8]),
    Text(&'a str),
    /// An array of this many items.
    Array(usize),
    /// A map of this many keys, each with its value.
    Map(usize),
    Bool(bool),
    Null,
}

/// One item as the walk reads it: what it holds, the bytes it is written
/// in, and the node after every node within it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Node<'a> {
    pub(crate) shape: Shape<'a>,
    /// The first byte of its head.
    pub(crate) start: usize,
    /// The byte after its last.
    pub(crate) end: usize,
    /// The index of the node after it and all it holds.
    pub(crate) next: usize,
}

/// A node no read item is: what an index past the nodes would name, which
/// no item is made with.
const NOWHERE: Node<'static> = Node {
    shape: Shape::Null,
    start: 0,
    end: 0,
    next: 0,
};

/// One item of a [`Document`](crate::Document): the outermost, or one a map
/// or an array holds.
#[derive(Debug, Clone, Copy)]
pub struct Item<'d> {
    nodes: &'d [Node<'d>],
    bytes: &'d [u8],
    index: usize,
}

/// What an item holds.
#[derive(Debug, Clone)]
pub enum Value<'d> {
    /// An integer, major type 0 or 1.
    Integer(Integer),
    /// A byte string.
    Bytes(&'d [u8]),
    /// A text string, which is UTF-8.
    Text(&'d str),
    /// An array, its items in order.
    Array(Items<'d>),
    /// A map, its keys in order, each with its value.
    Map(Entries<'d>),
    /// `false` or `true`.
    Bool(bool),
    /// `null`.
    Null,
}

impl<'d> Item<'d> {
    /// The item at `index` of `nodes`, read from `bytes`.
    pub(crate) const fn at(nodes: &'d [Node<'d>], bytes: &'d [u8], index: usize) -> Self {
        Self {
            nodes,
            bytes,
            index,
        }
    }

    /// Its node.
    fn node(&self) -> &'d Node<'d> {
        self.nodes.get(self.index).unwrap_or(&NOWHERE)
    }

    /// What it holds.
    #[must_use]
    pub fn value(&self) -> Value<'d> {
        let next = self.index.saturating_add(1);
        match self.node().shape {
            Shape::Integer(integer) => Value::Integer(integer),
            Shape::Bytes(bytes) => Value::Bytes(bytes),
            Shape::Text(text) => Value::Text(text),
            Shape::Array(left) => Value::Array(Items {
                nodes: self.nodes,
                bytes: self.bytes,
                next,
                left,
            }),
            Shape::Map(left) => Value::Map(Entries {
                nodes: self.nodes,
                bytes: self.bytes,
                next,
                left,
            }),
            Shape::Bool(value) => Value::Bool(value),
            Shape::Null => Value::Null,
        }
    }

    /// The bytes it is written in, head and all it holds, as they were
    /// handed over.
    #[must_use]
    pub fn raw(&self) -> &'d [u8] {
        let node = self.node();
        self.bytes.get(node.start..node.end).unwrap_or_default()
    }

    /// The integer it is, where it is one.
    #[must_use]
    pub fn integer(&self) -> Option<Integer> {
        match self.value() {
            Value::Integer(integer) => Some(integer),
            _ => None,
        }
    }

    /// The bytes of the byte string it is, where it is one.
    #[must_use]
    pub fn bytes(&self) -> Option<&'d [u8]> {
        match self.value() {
            Value::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }

    /// The text it is, where it is a text string.
    #[must_use]
    pub fn text(&self) -> Option<&'d str> {
        match self.value() {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The items of the array it is, where it is one.
    #[must_use]
    pub fn array(&self) -> Option<Items<'d>> {
        match self.value() {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    /// The entries of the map it is, where it is one.
    #[must_use]
    pub fn map(&self) -> Option<Entries<'d>> {
        match self.value() {
            Value::Map(entries) => Some(entries),
            _ => None,
        }
    }

    /// The boolean it is, where it is `false` or `true`.
    #[must_use]
    pub fn boolean(&self) -> Option<bool> {
        match self.value() {
            Value::Bool(value) => Some(value),
            _ => None,
        }
    }

    /// Whether it is `null`.
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self.value(), Value::Null)
    }
}

/// The items of an array, in order.
#[derive(Debug, Clone)]
pub struct Items<'d> {
    nodes: &'d [Node<'d>],
    bytes: &'d [u8],
    next: usize,
    left: usize,
}

impl<'d> Iterator for Items<'d> {
    type Item = Item<'d>;

    fn next(&mut self) -> Option<Item<'d>> {
        self.left = self.left.checked_sub(1)?;
        let item = Item::at(self.nodes, self.bytes, self.next);
        self.next = item.node().next;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl ExactSizeIterator for Items<'_> {}

/// The entries of a map, each key with its value, the keys in the order
/// they are written in, which is the order of their bytes.
#[derive(Debug, Clone)]
pub struct Entries<'d> {
    nodes: &'d [Node<'d>],
    bytes: &'d [u8],
    next: usize,
    left: usize,
}

impl<'d> Entries<'d> {
    /// The value of the key that is the integer `key`, where the map has
    /// one. No key is written twice, so there is at most one.
    #[must_use]
    pub fn integer(&self, key: i64) -> Option<Item<'d>> {
        self.clone()
            .find(|(found, _)| found.integer().and_then(Integer::to_i64) == Some(key))
            .map(|(_, value)| value)
    }

    /// The value of the key that is the text `key`, where the map has one.
    #[must_use]
    pub fn text(&self, key: &str) -> Option<Item<'d>> {
        self.clone()
            .find(|(found, _)| found.text() == Some(key))
            .map(|(_, value)| value)
    }
}

impl<'d> Iterator for Entries<'d> {
    type Item = (Item<'d>, Item<'d>);

    fn next(&mut self) -> Option<(Item<'d>, Item<'d>)> {
        self.left = self.left.checked_sub(1)?;
        let key = Item::at(self.nodes, self.bytes, self.next);
        let value = Item::at(self.nodes, self.bytes, key.node().next);
        self.next = value.node().next;
        Some((key, value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl ExactSizeIterator for Entries<'_> {}

#[cfg(test)]
mod tests;

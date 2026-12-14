//! `Lunarlight\Cbor\Item`, `Entries` and `Integer`: what a document holds,
//! kept as a tree that each item PHP holds shares.

use std::ops::Range;
use std::sync::Arc;

use ext_php_rs::binary::Binary;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::zend::ce;
use lunarlight_cbor::{Document, Value};

use super::Shape;

/// The items of a document, the outermost first, each with what it holds
/// and where it is written in the bytes the document was read from.
pub struct Tree {
    bytes: Vec<u8>,
    nodes: Vec<Node>,
}

/// An item of a tree: what it holds, with its strings and its items by
/// where they are, and where it is written.
struct Node {
    held: Held,
    raw: Range<usize>,
}

/// What an item holds.
enum Held {
    Integer(lunarlight_cbor::Integer),
    Bytes(Range<usize>),
    Text(Range<usize>),
    Array(Vec<usize>),
    Map(Vec<(usize, usize)>),
    Bool(bool),
    Null,
}

impl Tree {
    /// What the crate read of `bytes` in `document`.
    ///
    /// The items are walked with a stack of their own, as the crate walks
    /// the bytes, so no depth the limits let through is too deep for it.
    pub(super) fn of(bytes: &[u8], document: &Document<'_>) -> Self {
        let unread = || Node {
            held: Held::Null,
            raw: 0..0,
        };
        let mut nodes = vec![unread()];
        let mut left = vec![(document.root(), 0)];
        while let Some((item, at)) = left.pop() {
            let mut place = |child| {
                let index = nodes.len();
                nodes.push(unread());
                left.push((child, index));
                index
            };
            let held = match item.value() {
                Value::Integer(integer) => Held::Integer(integer),
                Value::Bytes(string) => Held::Bytes(within(bytes, string)),
                Value::Text(text) => Held::Text(within(bytes, text.as_bytes())),
                Value::Array(items) => Held::Array(items.map(&mut place).collect()),
                Value::Map(entries) => Held::Map(
                    entries
                        .map(|(key, value)| (place(key), place(value)))
                        .collect(),
                ),
                Value::Bool(value) => Held::Bool(value),
                Value::Null => Held::Null,
            };
            if let Some(node) = nodes.get_mut(at) {
                *node = Node {
                    held,
                    raw: within(bytes, item.raw()),
                };
            }
        }
        // Only the item's own bytes are kept: what follows a prefix is the
        // caller's, and may hold anything.
        let own = bytes.get(..document.length()).unwrap_or(bytes);
        Self {
            bytes: own.to_vec(),
            nodes,
        }
    }

    /// The item at `index`.
    fn node(&self, index: usize) -> Option<&Node> {
        self.nodes.get(index)
    }

    /// The bytes at `range`.
    fn bytes(&self, range: &Range<usize>) -> &[u8] {
        self.bytes.get(range.clone()).unwrap_or_default()
    }
}

/// Where `part`, which the crate read out of `whole`, is in it: the crate
/// copies nothing, so each string it gives is a part of the bytes it read.
fn within(whole: &[u8], part: &[u8]) -> Range<usize> {
    let start = part.as_ptr().addr().saturating_sub(whole.as_ptr().addr());
    start..start.saturating_add(part.len())
}

/// One item of a `Document`: the outermost, or one a map or an array
/// holds.
#[php_class]
#[php(name = "Lunarlight\\Cbor\\Item")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Item {
    tree: Arc<Tree>,
    index: usize,
}

#[php_impl]
impl Item {
    /// What it is.
    pub fn shape(&self) -> Shape {
        match self.held() {
            Some(Held::Integer(_)) => Shape::Integer,
            Some(Held::Bytes(_)) => Shape::Bytes,
            Some(Held::Text(_)) => Shape::Text,
            Some(Held::Array(_)) => Shape::Array,
            Some(Held::Map(_)) => Shape::Map,
            Some(Held::Bool(_)) => Shape::Bool,
            Some(Held::Null) | None => Shape::Null,
        }
    }

    /// The bytes it is written in, head and all it holds, as they were
    /// handed over.
    pub fn raw(&self) -> Binary<u8> {
        let raw = self.tree.node(self.index).map(|node| node.raw.clone());
        Binary::from(self.tree.bytes(&raw.unwrap_or_default()).to_vec())
    }

    /// The integer it is, where it is one.
    pub fn integer(&self) -> Option<Integer> {
        match self.held() {
            Some(Held::Integer(integer)) => Some(Integer(*integer)),
            _ => None,
        }
    }

    /// The bytes it is, where it is a string of bytes.
    pub fn bytes(&self) -> Option<Binary<u8>> {
        match self.held() {
            Some(Held::Bytes(range)) => Some(Binary::from(self.tree.bytes(range).to_vec())),
            _ => None,
        }
    }

    /// The text it is, where it is one.
    pub fn text(&self) -> Option<String> {
        match self.held() {
            Some(Held::Text(range)) => {
                Some(String::from_utf8_lossy(self.tree.bytes(range)).into_owned())
            }
            _ => None,
        }
    }

    /// The items it holds, in order, where it is an array.
    pub fn array(&self) -> Option<Vec<Item>> {
        match self.held() {
            Some(Held::Array(items)) => Some(
                items
                    .iter()
                    .map(|&index| Self::at(&self.tree, index))
                    .collect(),
            ),
            _ => None,
        }
    }

    /// Its keys and their values, where it is a map.
    pub fn map(&self) -> Option<Entries> {
        match self.held() {
            Some(Held::Map(pairs)) => Some(Entries {
                tree: Arc::clone(&self.tree),
                pairs: pairs.clone(),
            }),
            _ => None,
        }
    }

    /// The boolean it is, where it is `false` or `true`.
    pub fn boolean(&self) -> Option<bool> {
        match self.held() {
            Some(Held::Bool(value)) => Some(*value),
            _ => None,
        }
    }

    /// Whether it is `null`.
    pub fn is_null(&self) -> bool {
        matches!(self.held(), Some(Held::Null))
    }
}

impl Item {
    /// The item at `index` of `tree`.
    pub(super) fn at(tree: &Arc<Tree>, index: usize) -> Self {
        Self {
            tree: Arc::clone(tree),
            index,
        }
    }

    /// What it holds.
    fn held(&self) -> Option<&Held> {
        self.tree.node(self.index).map(|node| &node.held)
    }
}

/// The entries of a map, each key with its value, the keys in the order
/// they are written in, which is the order of their bytes. No key is
/// written twice, so a key looked up has one value at most.
#[php_class]
#[php(name = "Lunarlight\\Cbor\\Entries")]
#[php(implements(ce = ce::countable, stub = "\\Countable"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Entries {
    tree: Arc<Tree>,
    pairs: Vec<(usize, usize)>,
}

#[php_impl]
impl Entries {
    /// Each key with its value, in order.
    pub fn pairs(&self) -> Vec<Vec<Item>> {
        self.pairs
            .iter()
            .map(|&(key, value)| vec![Item::at(&self.tree, key), Item::at(&self.tree, value)])
            .collect()
    }

    /// How many keys the map has.
    pub fn count(&self) -> i64 {
        i64::try_from(self.pairs.len()).unwrap_or(i64::MAX)
    }

    /// The value of the key that is the integer `key`, where the map has
    /// one.
    pub fn integer(&self, key: i64) -> Option<Item> {
        self.found(|held| matches!(held, Held::Integer(found) if found.to_i64() == Some(key)))
    }

    /// The value of the key that is the text `key`, where the map has one.
    #[php(sensitive(key))]
    pub fn text(&self, key: &str) -> Option<Item> {
        self.found(
            |held| matches!(held, Held::Text(found) if self.tree.bytes(found) == key.as_bytes()),
        )
    }
}

impl Entries {
    /// The value of the first key `is` holds of.
    fn found(&self, is: impl Fn(&Held) -> bool) -> Option<Item> {
        self.pairs
            .iter()
            .find(|&&(key, _)| self.tree.node(key).is_some_and(|node| is(&node.held)))
            .map(|&(_, value)| Item::at(&self.tree, value))
    }
}

/// A CBOR integer: from −2⁶⁴ to 2⁶⁴ − 1, which no PHP integer holds all of.
/// It is written in decimal, with a `-` before one below zero.
#[php_class]
#[php(name = "Lunarlight\\Cbor\\Integer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Integer(lunarlight_cbor::Integer);

#[php_impl]
impl Integer {
    /// Whether it is below zero.
    pub fn is_negative(&self) -> bool {
        self.0.is_negative()
    }

    /// The integer, where a PHP integer holds it, as every label and
    /// algorithm of COSE is held.
    pub fn to_int(&self) -> Option<i64> {
        self.0.to_i64()
    }

    /// The integer in decimal, with a `-` before one below zero.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

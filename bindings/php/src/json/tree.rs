//! What the crate read of a text, kept as a tree that every `Node` and
//! `Key` PHP holds shares, and `Lunarlight\Json\Node` and `Key`.

use std::ops::Range;
use std::sync::Arc;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_json::{Document as Read, Options, Value as Said};

use super::{Integers, JsonError, Pointer, value};
use crate::failure;
use crate::number::whole;
use crate::thrown::made_by_factories;
use crate::units::TimeUnit;

/// A text read as JSON: the text, the options it was read with, every
/// value in the order it starts in the text, and each member whose key an
/// earlier member of its object has. An empty one, of no text, is what an
/// object PHP makes with no constructor holds, which PHP never makes of a
/// final class of an extension.
#[derive(Default)]
pub(super) struct Tree {
    text: String,
    options: Options,
    values: Vec<Value>,
    /// The earlier member and the later, each by its place in `values`.
    duplicates: Vec<(usize, usize)>,
}

/// One value, as the crate read it.
struct Value {
    kind: &'static str,
    span: Range<usize>,
    /// Its key's bytes, with the quotes, and what the key says.
    key: Option<(Range<usize>, Words)>,
    said: Saying,
    parent: Option<usize>,
    /// Its place among its parent's members or elements.
    index: usize,
    /// The place in `values` past everything within it: its members and
    /// elements, and theirs, are the values between it and this.
    end: usize,
    shadowed: bool,
}

/// What a scalar says.
enum Saying {
    Nothing,
    Bool(bool),
    /// A number, as its bytes write it.
    Number(Range<usize>),
    String(Words),
}

/// What a string or a key says: the bytes of the text that spell it as
/// they are, or, where an escape is read, what it reads as.
enum Words {
    At(Range<usize>),
    Read(String),
}

impl Words {
    /// `said`, which `range` of `text` spells as it is unless an escape in
    /// it is read.
    fn of(text: &str, range: Range<usize>, said: &str) -> Self {
        if text.get(range.clone()) == Some(said) {
            Self::At(range)
        } else {
            Self::Read(said.to_owned())
        }
    }
}

impl Tree {
    /// What the crate read of `text` in `document`, with `options`.
    ///
    /// The values are taken in the order the crate lists them, a value
    /// before everything within it, so the place of each one's parent is
    /// known before it, and what each holds is counted from the last value
    /// back: nothing is walked by a call for each level.
    pub(super) fn of(text: &str, options: Options, document: &Read<'_>) -> Self {
        let mut values: Vec<Value> = Vec::new();
        for node in document.nodes() {
            let span = node.span();
            let inner = span.start.saturating_add(1)..span.end.saturating_sub(1);
            let (kind, said) = match node.value() {
                Said::Null => ("null", Saying::Nothing),
                Said::Bool(flag) => ("bool", Saying::Bool(flag)),
                Said::Number(_) => ("number", Saying::Number(span.clone())),
                Said::String(said) => ("string", Saying::String(Words::of(text, inner, said))),
                Said::Array(_) => ("array", Saying::Nothing),
                Said::Object(_) => ("object", Saying::Nothing),
            };
            let key = node.key().map(|key| {
                let span = key.span();
                let inner = span.start.saturating_add(1)..span.end.saturating_sub(1);
                (span, Words::of(text, inner, key.name()))
            });
            let parent = node
                .parent()
                .and_then(|parent| place(&values, parent.span().start));
            let end = values.len().saturating_add(1);
            values.push(Value {
                kind,
                span,
                key,
                said,
                parent,
                index: node.index(),
                end,
                shadowed: node.is_shadowed(),
            });
        }
        for at in (0..values.len()).rev() {
            let (end, parent) = values
                .get(at)
                .map_or((0, None), |value| (value.end, value.parent));
            if let Some(parent) = parent.and_then(|parent| values.get_mut(parent)) {
                parent.end = parent.end.max(end);
            }
        }
        let duplicates = document
            .duplicates()
            .filter_map(|(earlier, later)| {
                Some((
                    place(&values, earlier.span().start)?,
                    place(&values, later.span().start)?,
                ))
            })
            .collect();
        Self {
            text: text.to_owned(),
            options,
            values,
            duplicates,
        }
    }

    /// The text read again, with the options it was read with the first
    /// time, as the crate plans on it.
    ///
    /// # Errors
    ///
    /// An `Error` where it is not read, which a text read once always is.
    pub(super) fn read(&self) -> Result<Read<'_>, PhpException> {
        let unread = failure::failed("a text read once is read again", "the crate refused it");
        lunarlight_json::parse(&self.text, &self.options).or(Err(unread))
    }

    /// The options the text was read with.
    pub(super) const fn options(&self) -> &Options {
        &self.options
    }

    /// How many values the text has.
    pub(super) fn len(&self) -> usize {
        self.values.len()
    }

    /// Each member whose key an earlier member of its object has, with
    /// that earlier member, each by its place.
    pub(super) fn duplicates(&self) -> &[(usize, usize)] {
        &self.duplicates
    }

    /// The place of the value the crate's `node` is, of the text read
    /// again.
    pub(super) fn place_of(&self, node: &lunarlight_json::Node<'_>) -> Option<usize> {
        place(&self.values, node.span().start)
    }

    /// The kind of the value at `at`.
    pub(super) fn kind(&self, at: usize) -> &'static str {
        self.values.get(at).map_or("null", |value| value.kind)
    }

    /// The bytes of the value at `at`.
    pub(super) fn span(&self, at: usize) -> Range<usize> {
        self.values.get(at).map_or(0..0, |value| value.span.clone())
    }

    /// The bytes of the key of the value at `at`, its quotes among them,
    /// and none for a value that has no key.
    pub(super) fn key_span(&self, at: usize) -> Range<usize> {
        let key = self.values.get(at).and_then(|value| value.key.as_ref());
        key.map_or(0..0, |(range, _)| range.clone())
    }

    /// What the string or the key `words` says.
    fn words<'a>(&'a self, words: &'a Words) -> &'a str {
        match words {
            Words::At(range) => self.text.get(range.clone()).unwrap_or_default(),
            Words::Read(said) => said,
        }
    }

    /// What the key of the value at `at` says, or nothing, `""`, for an
    /// element or the document's own value.
    pub(super) fn name(&self, at: usize) -> &str {
        self.values
            .get(at)
            .and_then(|value| value.key.as_ref())
            .map_or("", |(_, name)| self.words(name))
    }

    /// The number at `at`, as it is written, or nothing where the value
    /// there is no number.
    pub(super) fn number(&self, at: usize) -> Option<&str> {
        match &self.values.get(at)?.said {
            Saying::Number(range) => self.text.get(range.clone()),
            _ => None,
        }
    }

    /// What the value at `at` says, as PHP's value: what a string says once
    /// its escapes are read, a number as it is written, or a bool; `null`
    /// for any other value.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the text.
    pub(super) fn said(&self, at: usize) -> Result<Zval, PhpException> {
        let mut said = Zval::new();
        match self.values.get(at).map(|value| &value.said) {
            Some(Saying::String(words)) => said.set_string(self.words(words), false)?,
            Some(Saying::Number(_)) => {
                said.set_string(self.number(at).unwrap_or_default(), false)?;
            }
            Some(Saying::Bool(flag)) => said.set_bool(*flag),
            Some(Saying::Nothing) | None => said.set_null(),
        }
        Ok(said)
    }

    /// The members or elements of the value at `at`, by their places, in
    /// the order they are written.
    pub(super) fn children(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        let end = self.values.get(at).map_or(at, |value| value.end);
        std::iter::successors(Some(at.saturating_add(1)), move |child| {
            self.values.get(*child).map(|value| value.end)
        })
        .take_while(move |child| *child < end)
    }

    /// The path to the value at `at` from the document's own value, its
    /// outermost step first: a key for each object it is in and an index
    /// for each array.
    fn path(&self, at: usize) -> Vec<Step<'_>> {
        let mut path: Vec<Step<'_>> = std::iter::successors(Some(at), |at| {
            self.values.get(*at).and_then(|value| value.parent)
        })
        .filter_map(|at| {
            let value = self.values.get(at)?;
            value.parent?;
            Some(match &value.key {
                Some((_, name)) => Step::Key(self.words(name)),
                None => Step::Index(value.index),
            })
        })
        .collect();
        path.reverse();
        path
    }
}

/// A step of a path as the tree holds it.
enum Step<'a> {
    Key(&'a str),
    Index(usize),
}

/// The place in `values` of the value that starts at `start`: no two start
/// at one byte, and they are in the order they start.
fn place(values: &[Value], start: usize) -> Option<usize> {
    values
        .binary_search_by_key(&start, |value| value.span.start)
        .ok()
}

/// A span as PHP holds it, `[start, end]`.
pub(super) fn span(range: &Range<usize>) -> Vec<i64> {
    vec![whole(range.start), whole(range.end)]
}

/// One value of a document: its kind, its bytes, and whether a later member
/// of its object hides it. What it says, its key and the path to it may be
/// a credential, and are read through methods. Only a document makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\Node")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct Node {
    tree: Arc<Tree>,
    at: usize,
}

#[php_impl]
impl Node {
    /// What it is: `null`, `bool`, `number`, `string`, `array` or
    /// `object`.
    #[php(getter)]
    pub fn get_kind(&self) -> &'static str {
        self.tree.kind(self.at)
    }

    /// Its bytes, `[start, end]`, from its first to past its last: from the
    /// quote that opens a string to past the one that closes it.
    #[php(getter)]
    pub fn get_span(&self) -> Vec<i64> {
        span(&self.tree.span(self.at))
    }

    /// Whether a later member of its object has the same key, so that a
    /// reader that keeps one of the two never sees this one.
    #[php(getter)]
    pub fn get_shadowed(&self) -> bool {
        self.tree
            .values
            .get(self.at)
            .is_some_and(|value| value.shadowed)
    }

    /// The path to it from the document's own value: a key for each object
    /// it is in and an index for each array. One that is shadowed is named
    /// as the member that hides it is.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the list.
    pub fn path(&self) -> Result<Zval, PhpException> {
        let mut path = ZendHashTable::new();
        for step in self.tree.path(self.at) {
            let mut written = Zval::new();
            match step {
                Step::Key(key) => written.set_string(key, false)?,
                Step::Index(index) => written.set_long(whole(index)),
            }
            path.push(written)?;
        }
        listed(path)
    }

    /// Its key, where it is the value of a member of an object.
    pub fn key(&self) -> Option<Key> {
        let value = self.tree.values.get(self.at)?;
        value.key.as_ref().map(|_| Key {
            tree: Arc::clone(&self.tree),
            at: self.at,
        })
    }

    /// What its key says, and nothing, `""`, for an element or the
    /// document's own value: the name a member is looked up by.
    pub fn name(&self) -> String {
        self.tree.name(self.at).to_owned()
    }

    /// What a string says once its escapes are read, a number as it is
    /// written, or a bool; `null` for any other value.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the text.
    pub fn said(&self) -> Result<Zval, PhpException> {
        self.tree.said(self.at)
    }

    /// Its members' values or its elements, in the order they are written;
    /// none for a scalar.
    pub fn children(&self) -> Vec<Self> {
        self.tree
            .children(self.at)
            .map(|at| Self::at(&self.tree, at))
            .collect()
    }

    /// What it says, as a value: `null`, a bool, a string, a `JsonNumber`, a
    /// list, or a `JsonObject`, in which a key written twice holds the
    /// later value.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the values.
    pub fn value(&self) -> Result<Zval, PhpException> {
        value::of(&self.tree, self.at)
    }

    /// The pointer that names it from the document's own value, as its
    /// path does.
    pub fn pointer(&self) -> Pointer {
        let tokens = self.tree.path(self.at).into_iter().map(|step| match step {
            Step::Key(key) => key.to_owned(),
            Step::Index(index) => index.to_string(),
        });
        Pointer::of(
            tokens.fold(lunarlight_json::Pointer::root(), |pointer, token| {
                pointer.child(token)
            }),
        )
    }

    /// The nanoseconds a number counts in `unit`, as a service names a wait
    /// in a body, read as the crate's `Node::duration` reads it: exactly as
    /// it is written in decimal, a part of a nanosecond taken as a whole
    /// one. They are a decimal text, as more than PHP's integer holds may
    /// be asked for, or `null` for any other value, a number of more than
    /// `Duration::MOST_DECIMAL_BYTES`, one below nothing, or one past 2⁶⁴
    /// seconds.
    pub fn nanoseconds(&self, unit: TimeUnit) -> Option<String> {
        let number = self.tree.number(self.at)?;
        lunarlight_units::time::decimal(number, unit.read())
            .map(|length| length.as_nanos().to_string())
    }

    /// It written as RFC 8785, the JSON Canonicalization Scheme, writes it,
    /// for a hash or a signature over it, `integers` taken as it says.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::Repeated` for an object with a key twice,
    /// `Reason::Overflow` for a number past the largest double, and
    /// `Reason::Inexact` for an integer no double holds, unless `integers`
    /// is `Integers::Rounded`.
    pub fn canonical(&self, integers: Option<Integers>) -> Result<String, PhpException> {
        let document = self.tree.read()?;
        let start = self.tree.span(self.at).start;
        // Made before it is known to be needed, as the text read again has
        // every value it had, and a closure for it would be code no call
        // runs.
        let missing = failure::failed("a value of a text read again", "it is not there");
        let node = document.nodes().find(|node| node.span().start == start);
        node.ok_or(missing)?
            .canonical(Integers::or_exact(integers))
            .map_err(JsonError::thrown)
    }
}

impl Node {
    /// The value at `at` of `tree`.
    pub(super) fn at(tree: &Arc<Tree>, at: usize) -> Self {
        Self {
            tree: Arc::clone(tree),
            at,
        }
    }
}

/// `list` as PHP's array.
///
/// # Errors
///
/// None in practice: memory for the array.
pub(super) fn listed(list: ZBox<ZendHashTable>) -> Result<Zval, PhpException> {
    list.into_zval(false).map_err(PhpException::from)
}

/// The key of a member: its bytes, its quotes among them, and what it says,
/// which may be a credential and is read through `name()`. Only a node
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\Key")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Key {
    tree: Arc<Tree>,
    at: usize,
}

#[php_impl]
impl Key {
    /// Its bytes, `[start, end]`, its quotes among them.
    #[php(getter)]
    pub fn get_span(&self) -> Vec<i64> {
        span(&self.tree.key_span(self.at))
    }

    /// What it says, its escapes read.
    pub fn name(&self) -> String {
        self.tree.name(self.at).to_owned()
    }
}

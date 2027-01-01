//! `Lunarlight\Json\Json`, which reads a text, and `Document`, a text read.

use std::sync::Arc;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_json::Options;

use super::edit::{index_of, new, path, steps};
use super::options::{options, text};
use super::tree::{Node, Tree, span};
use super::{Edits, Integers, Itemised, JsonError, Layout, Limits, NewValue, Pointer, value};
use crate::failure;
use crate::thrown::made_by_factories;

/// JSON as RFC 8259 defines it, read as the crate reads it: every value
/// with the bytes it stands at, a key written twice noticed and never
/// dropped, and the same refusals by the same names. PHP's own
/// `json_decode()` keeps the last of two keys without a word, reads a
/// number as a float that loses what was written, and says less of why it
/// refuses. Its methods are static, and nothing makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\Json")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Json;

#[php_impl]
impl Json {
    /// `text` read as one JSON value within `limits`, or the reader's own,
    /// what is added to it laid out as `layout` says where it shows no
    /// layout of its own. A byte order mark at its start is passed over. A
    /// key an earlier member of its object has is kept, and
    /// `Document::$duplicates` lists it.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::TooLarge` for a text past the limits,
    /// `Reason::TooDeep` for one nested past them, and of the reason that
    /// says what is wrong for one that is not JSON, a byte that is not
    /// UTF-8 among it.
    #[php(sensitive(text))]
    pub fn parse(
        text: BinarySlice<u8>,
        limits: Option<&Limits>,
        layout: Option<&Layout>,
    ) -> Result<Document, PhpException> {
        Document::read(text.into(), limits, layout, false)
    }

    /// `text` read as `parse()` reads it, and refused where an object has a
    /// key more than once: of two members with one key, some readers take
    /// the first and others the last, so a stranger's text that has one
    /// says two things.
    ///
    /// # Errors
    ///
    /// As `parse()`, and a `JsonError` of `Reason::Repeated` at the later
    /// key of the first key an object has twice.
    #[php(sensitive(text))]
    pub fn parse_unique(
        text: BinarySlice<u8>,
        limits: Option<&Limits>,
        layout: Option<&Layout>,
    ) -> Result<Document, PhpException> {
        Document::read(text.into(), limits, layout, true)
    }

    /// `bytes` read as one JSON object, as `parseUnique()` reads a text:
    /// what a stranger sends, an answer, a delivery or a record, is read
    /// for its members by name, so a value that is no object names none.
    ///
    /// # Errors
    ///
    /// As `parseUnique()`, and a `JsonError` of `Reason::NotAnObject` at
    /// the value where it is no object.
    #[php(sensitive(bytes))]
    pub fn parse_object(
        bytes: BinarySlice<u8>,
        limits: Option<&Limits>,
        layout: Option<&Layout>,
    ) -> Result<Document, PhpException> {
        Document::object(bytes.into(), limits, layout)
    }

    /// `bytes` read item by item, within `limits` or the reader's own, at the
    /// lists `way` leads to: a list of the name of each member on the way,
    /// `null` for every one, and the text's own value where it is empty. So
    /// one item that is nested too deep, or is no JSON inside, costs no
    /// other. What lies beside the way reads as `0`, but for the members of
    /// the text's own value that `beside` names.
    ///
    /// # Errors
    ///
    /// As `parseUnique()` for the text around its items, and a `TypeError`
    /// where a step of `way` is neither a text nor `null`.
    #[php(sensitive(bytes))]
    pub fn itemised(
        bytes: BinarySlice<u8>,
        way: &ZendHashTable,
        beside: Option<Vec<String>>,
        limits: Option<&Limits>,
    ) -> Result<Itemised, PhpException> {
        Itemised::read(bytes.into(), way, &beside.unwrap_or_default(), limits)
    }

    /// What `text` says, as `Document::value()` gives it.
    ///
    /// # Errors
    ///
    /// As `parseUnique()`.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>, limits: Option<&Limits>) -> Result<Zval, PhpException> {
        Document::read(text.into(), limits, None, true)?.value()
    }

    /// `text` written as a JSON string, its quotes among it, as
    /// `JSON.stringify` and the canonical form write one.
    #[php(sensitive(text))]
    pub fn quoted(text: &str) -> String {
        lunarlight_json::quoted(text)
    }

    /// `value` as ECMAScript writes a double, which is how `JSON.stringify`
    /// and RFC 8785 write a number: its shortest digits that read back as
    /// it, and `0` for either zero. Null for a value that is no number or is
    /// infinite, which JSON writes no number for.
    pub fn number(value: f64) -> Option<String> {
        lunarlight_json::number(value)
    }
}

/// A text read as JSON: each of its values, where it stands, and each key
/// an object has twice. What it says is read through its methods, and the
/// edits it plans are planned on the text it was read from.
#[php_class]
#[php(name = "Lunarlight\\Json\\Document")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Document {
    tree: Arc<Tree>,
}

#[php_impl]
impl Document {
    /// Each key an earlier member of its object has, as the spans of that
    /// earlier key and its own, `[[start, end], [start, end]]`, in the
    /// order the later ones are written.
    #[php(getter)]
    pub fn get_duplicates(&self) -> Vec<Vec<Vec<i64>>> {
        let key = |at: usize| span(&self.tree.key_span(at));
        self.tree
            .duplicates()
            .iter()
            .map(|(earlier, later)| vec![key(*earlier), key(*later)])
            .collect()
    }

    /// The text it was read from, which every span counts in.
    pub fn text(&self) -> String {
        self.tree.text().to_owned()
    }

    /// Every value, in the order it starts in the text, the document's own
    /// first.
    pub fn values(&self) -> Vec<Node> {
        (0..self.tree.len())
            .map(|at| Node::at(&self.tree, at))
            .collect()
    }

    /// The value the text is.
    pub fn root(&self) -> Node {
        Node::at(&self.tree, 0)
    }

    /// What the text says: `null`, a bool, a string, a `JsonNumber`, a
    /// list, or a `JsonObject`.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::Repeated` at the later key of the first
    /// key an object has twice: some readers take the first and others the
    /// last, so the text says two things.
    pub fn value(&self) -> Result<Zval, PhpException> {
        if !self.tree.duplicates().is_empty() {
            let document = self.tree.read()?;
            // The crate refuses every text with a key twice.
            let unique = lunarlight_json::parse_unique(document.text(), self.tree.options());
            let refused = unique.err().map(JsonError::thrown);
            let unrefused = ("a text with a key twice is refused", "it was read");
            return Err(refused.ok_or(unrefused).unwrap_or_else(failure::unmet));
        }
        value::of(&self.tree, 0)
    }

    /// The value `pointer` names, where there is one: each token a key of an
    /// object, the last member with it, or an index of an array. `null`
    /// where a token names nothing.
    ///
    /// # Errors
    ///
    /// None in practice: an `Error` where the text is not read again.
    pub fn pointed(&self, pointer: &Pointer) -> Result<Option<Node>, PhpException> {
        let document = self.tree.read()?;
        let node = document.pointed(&pointer.0);
        let at = node.and_then(|node| self.tree.place_of(&node));
        Ok(at.map(|at| Node::at(&self.tree, at)))
    }

    /// The text written as RFC 8785, the JSON Canonicalization Scheme,
    /// writes it, for a hash or a signature over it, `integers` taken as it
    /// says.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::Repeated` for an object with a key twice,
    /// `Reason::Overflow` for a number past the largest double, and
    /// `Reason::Inexact` for an integer no double holds, unless `integers`
    /// is `Integers::Rounded`.
    pub fn canonical(&self, integers: Option<Integers>) -> Result<String, PhpException> {
        let document = self.tree.read()?;
        document
            .canonical(Integers::or_exact(integers))
            .map_err(JsonError::thrown)
    }

    /// Replaces the value `path` names, a list of keys and indexes, with
    /// `value`, written as this document writes one. A value that already
    /// says what `value` says is left as it is.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::NoPath` or `Reason::Mismatch` where the
    /// path leads nowhere, `Reason::Spelling` for a number JSON does not
    /// spell so or a raw value that is not one JSON value, and
    /// `Reason::TooLarge` or `Reason::TooDeep` where the text would pass
    /// the document's limits.
    #[php(sensitive(value))]
    pub fn set(&self, path: &ZendHashTable, value: &NewValue) -> Result<Edits, PhpException> {
        let path = self::path(path)?;
        let document = self.tree.read()?;
        let planned = document.set(&steps(&path), &new(&value.0));
        planned.map(Edits).map_err(JsonError::thrown)
    }

    /// Sets the value `path` names, as `set()` does, and adds the keys on
    /// the way that are missing, each as an object within the one before.
    ///
    /// # Errors
    ///
    /// As `set()`; an index that is missing is `Reason::NoPath`: no element
    /// is added to an array.
    #[php(sensitive(value))]
    pub fn put(&self, path: &ZendHashTable, value: &NewValue) -> Result<Edits, PhpException> {
        let path = self::path(path)?;
        let document = self.tree.read()?;
        let planned = document.put(&steps(&path), &new(&value.0));
        planned.map(Edits).map_err(JsonError::thrown)
    }

    /// Adds a member of `key` and `value` to the object `path` names, in
    /// the object's own layout. Where the object's keys are in order, the
    /// member goes where its key belongs, and otherwise last.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::NoPath` or `Reason::Mismatch` where the
    /// path leads to no object, `Reason::KeyExists` where the object has
    /// the key, and as `set()` for the value.
    #[php(sensitive(key, value))]
    pub fn insert(
        &self,
        path: &ZendHashTable,
        key: &str,
        value: &NewValue,
    ) -> Result<Edits, PhpException> {
        let path = self::path(path)?;
        let document = self.tree.read()?;
        let planned = document.insert(&steps(&path), key, &new(&value.0));
        planned.map(Edits).map_err(JsonError::thrown)
    }

    /// Adds a member as `insert()` does, at `index` among the object's
    /// members: 0 for the first, and their count for after the last.
    ///
    /// # Errors
    ///
    /// As `insert()`, a `JsonError` of `Reason::NoPath` where `index` is
    /// past the last member, and a `ValueError` where it is below 0.
    #[php(sensitive(key, value))]
    pub fn insert_at(
        &self,
        path: &ZendHashTable,
        index: i64,
        key: &str,
        value: &NewValue,
    ) -> Result<Edits, PhpException> {
        let path = self::path(path)?;
        let index = index_of(index)?;
        let document = self.tree.read()?;
        let planned = document.insert_at(&steps(&path), index, key, &new(&value.0));
        planned.map(Edits).map_err(JsonError::thrown)
    }

    /// Takes out the member or element `path` names, with one comma and the
    /// space between it and its neighbour. Every member of its object with
    /// the same key goes too, so that no value it hid comes back.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::NoPath` or `Reason::Mismatch` where the
    /// path leads nowhere, and `Reason::NoPath` for the empty path.
    pub fn remove(&self, path: &ZendHashTable) -> Result<Edits, PhpException> {
        let path = self::path(path)?;
        let document = self.tree.read()?;
        let planned = document.remove(&steps(&path));
        planned.map(Edits).map_err(JsonError::thrown)
    }

    /// Gives the member `path` names the key `key`, written as this
    /// document writes one.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::NoPath` or `Reason::Mismatch` where the
    /// path leads to no member, `Reason::KeyExists` where another member of
    /// the object has `key`, and `Reason::DuplicateKey` where another has
    /// the key it has.
    #[php(sensitive(key))]
    pub fn rename(&self, path: &ZendHashTable, key: &str) -> Result<Edits, PhpException> {
        let path = self::path(path)?;
        let document = self.tree.read()?;
        let planned = document.rename(&steps(&path), key);
        planned.map(Edits).map_err(JsonError::thrown)
    }
}

impl Document {
    /// `bytes` read within `limits` and with `layout`, each key once where
    /// `unique` asks it.
    pub(super) fn read(
        bytes: &[u8],
        limits: Option<&Limits>,
        layout: Option<&Layout>,
        unique: bool,
    ) -> Result<Self, PhpException> {
        let options = options(limits, layout);
        let text = text(bytes, &Limits::or_own(limits)).map_err(JsonError::thrown)?;
        let read = if unique {
            lunarlight_json::parse_unique(text, &options)
        } else {
            lunarlight_json::parse(text, &options)
        };
        let document = read.map_err(JsonError::thrown)?;
        Ok(Self {
            tree: Arc::new(Tree::of(text, options, &document)),
        })
    }

    /// `bytes` read as one object within `limits` and with `layout`, as
    /// the crate's `parse_object` reads them.
    pub(super) fn object(
        bytes: &[u8],
        limits: Option<&Limits>,
        layout: Option<&Layout>,
    ) -> Result<Self, PhpException> {
        let options = options(limits, layout);
        let read = lunarlight_json::parse_object(bytes, &options);
        let document = read.map_err(JsonError::thrown)?;
        Ok(Self::of(&document, options))
    }

    /// `document`, which the crate read with `options`, as PHP holds it.
    pub(super) fn of(document: &lunarlight_json::Document<'_>, options: Options) -> Self {
        Self {
            tree: Arc::new(Tree::of(document.text(), options, document)),
        }
    }

    /// The same document once more, which shares what was read.
    pub(super) fn again(&self) -> Self {
        Self {
            tree: Arc::clone(&self.tree),
        }
    }

    /// The tree the text was read into, which an envelope's values share.
    pub(super) const fn tree(&self) -> &Arc<Tree> {
        &self.tree
    }
}

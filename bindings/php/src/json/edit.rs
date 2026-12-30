//! `Lunarlight\Json\NewValue`, the values an edit writes, `Edits` and their
//! `Replacement`s, and `Session`, several edits made on one text.

use std::sync::Arc;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_json::{New, Step};

use super::options::{indented, options};
use super::tree::span;
use super::{JsonError, Layout, Limits, LineEnd};
use crate::failure;
use crate::number::count;
use crate::thrown::made_by_factories;

/// A value a caller writes, as PHP holds it until it is written. `null`
/// is what an object PHP makes with no constructor holds, which PHP never
/// makes of a final class of an extension.
#[derive(Default)]
pub(super) enum Held {
    #[default]
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Arc<Held>>),
    Object(Vec<(String, Arc<Held>)>),
    Raw(String),
}

/// A value to write: `null`, a bool, a number spelled as it is to be
/// written, a string, an array, an object whose members keep their order
/// and a key given twice, or a value written as JSON already. An edit
/// writes it in the document's own style, and `compact()` and `indented()`
/// on its own. It may be a credential on its way into a file, so nothing of
/// it is shown. Only its factories make one.
#[php_class]
#[php(name = "Lunarlight\\Json\\NewValue")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone)]
pub struct NewValue(pub(super) Arc<Held>);

/// `null`: what `null()` answers, and what the object holds that PHP makes
/// before it refuses `new`.
impl Default for NewValue {
    fn default() -> Self {
        Self::null()
    }
}

#[php_impl]
impl NewValue {
    /// `null`.
    pub fn null() -> Self {
        Self(Arc::new(Held::Null))
    }

    /// `true` or `false`.
    pub fn bool(value: bool) -> Self {
        Self(Arc::new(Held::Bool(value)))
    }

    /// A number, as it is to be written: `-0`, `12`, `1.50`, `6.02e23`. It
    /// is read where it is made, as the crate's `New::number` reads it, so
    /// a text handed over as a number is one number and nothing more.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::Spelling` where JSON does not spell a
    /// number so.
    #[php(sensitive(written))]
    pub fn number(written: String) -> Result<Self, PhpException> {
        New::number(&written).map_err(JsonError::thrown)?;
        Ok(Self(Arc::new(Held::Number(written))))
    }

    /// A string, as it reads.
    #[php(sensitive(text))]
    pub fn string(text: String) -> Self {
        Self(Arc::new(Held::String(text)))
    }

    /// An array of the values `items`, in their order.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an item is not a `NewValue`.
    #[php(sensitive(items))]
    pub fn array(items: &ZendHashTable) -> Result<Self, PhpException> {
        Ok(Self(Arc::new(Held::Array(self::items(items)?))))
    }

    /// An array of the strings `texts`, in their order, as the crate's
    /// `New::strings` is.
    #[php(sensitive(texts))]
    pub fn strings(texts: Vec<String>) -> Self {
        let items = texts
            .into_iter()
            .map(|text| Arc::new(Held::String(text)))
            .collect();
        Self(Arc::new(Held::Array(items)))
    }

    /// An object of the members `members`, each `[key, value]`, in their
    /// order; a key given twice is written twice.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member is not a key and a `NewValue`.
    #[php(sensitive(members))]
    pub fn object(members: &ZendHashTable) -> Result<Self, PhpException> {
        Ok(Self(Arc::new(Held::Object(self::members(members)?))))
    }

    /// A value written as JSON already, such as one read from another
    /// document, put in as it is: it is not read where it is made, as the
    /// crate's `New::Raw` is not. An edit reads it first, and refuses it
    /// unless it is one JSON value with nothing around it; `compact()` and
    /// `indented()` write it unread.
    #[php(sensitive(text))]
    pub fn raw(text: String) -> Self {
        Self(Arc::new(Held::Raw(text)))
    }

    /// It written as compact JSON, as `JSON.stringify` writes it: on one
    /// line with no space, an object's members in the order given, and
    /// strings as `Json::quoted()` writes them. A number and a raw value
    /// are written as they are given, unread.
    pub fn compact(&self) -> String {
        new(&self.0).compact()
    }

    /// It laid out over lines, as `JSON.stringify(value, null, 2)` writes
    /// it: each member and element on a line of its own, ended by
    /// `lineEnd` and indented by `indent`, a number of spaces or `'tab'`,
    /// for each level, `": "` after each key, and `[]` and `{}` for an
    /// array and an object with nothing in them. No line end follows it.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::TooWide` for more than
    /// `Layout::MOST_INDENT` spaces, a `ValueError` for an indent below 0
    /// or a text other than `'tab'`, and a `TypeError` for one that is
    /// neither.
    pub fn indented(
        &self,
        indent: Option<&Zval>,
        line_end: Option<LineEnd>,
    ) -> Result<String, PhpException> {
        let line_end = line_end.unwrap_or_default().read();
        Ok(new(&self.0).indented(indented(indent)?, line_end))
    }
}

/// The values PHP holds in `items`, each a `NewValue`, in their order.
///
/// # Errors
///
/// A `TypeError` where an item is not a `NewValue`.
pub(super) fn items(items: &ZendHashTable) -> Result<Vec<Arc<Held>>, PhpException> {
    items.values().map(held).collect()
}

/// The members PHP holds in `members`, each `[key, NewValue]`, in their
/// order.
///
/// # Errors
///
/// A `TypeError` where a member is not a key and a `NewValue`.
pub(super) fn members(members: &ZendHashTable) -> Result<Vec<(String, Arc<Held>)>, PhpException> {
    members.values().map(member).collect()
}

/// The value PHP holds in `value`, which is a `NewValue`.
fn held(value: &Zval) -> Result<Arc<Held>, PhpException> {
    value
        .extract::<ClassRef<NewValue>>()
        .map(|value| Arc::clone(&value.0))
        .ok_or_else(|| failure::type_error("a NewValue was expected"))
}

/// The member PHP holds in `value`, which is `[key, NewValue]`.
fn member(value: &Zval) -> Result<(String, Arc<Held>), PhpException> {
    let pair = value.array().map(|pair| {
        let mut parts = pair.values();
        (parts.next(), parts.next(), parts.next())
    });
    match pair {
        Some((Some(key), Some(value), None)) => {
            let key = key.str().map(str::to_owned);
            let key = key.ok_or_else(|| failure::type_error("a member's key is a text"))?;
            Ok((key, held(value)?))
        }
        _ => Err(failure::type_error("a member is [key, NewValue]")),
    }
}

/// `held` as the crate's value, which borrows it.
///
/// The value is the caller's, and may nest as deep as it likes, so it is
/// walked with a list of what is left, and each array or object is made
/// once its items are, rather than by a call for each level.
pub(super) fn new(held: &Held) -> New<'_> {
    let mut left: Vec<(&Held, bool)> = vec![(held, false)];
    let mut made: Vec<New<'_>> = Vec::new();
    while let Some((held, opened)) = left.pop() {
        match held {
            Held::Array(items) if !opened => {
                left.push((held, true));
                left.extend(items.iter().rev().map(|item| (&**item, false)));
            }
            Held::Object(members) if !opened => {
                left.push((held, true));
                left.extend(members.iter().rev().map(|(_, value)| (&**value, false)));
            }
            Held::Array(items) => {
                let items = made.split_off(made.len().saturating_sub(items.len()));
                made.push(New::Array(items));
            }
            Held::Object(members) => {
                let values = made.split_off(made.len().saturating_sub(members.len()));
                let keys = members.iter().map(|(key, _)| key.as_str());
                made.push(New::Object(keys.zip(values).collect()));
            }
            Held::Null => made.push(New::Null),
            Held::Bool(value) => made.push(New::Bool(*value)),
            // Read where it was made, so it is a number; were it not, an
            // edit would read it as the raw text it is, and refuse it.
            Held::Number(written) => {
                made.push(New::number(written).unwrap_or(New::Raw(written)));
            }
            Held::String(text) => made.push(New::String(text)),
            Held::Raw(text) => made.push(New::Raw(text)),
        }
    }
    made.pop().unwrap_or(New::Null)
}

/// A step of a path as PHP gave it.
pub(super) enum Given {
    Key(String),
    Index(usize),
}

/// The path PHP gave, each step a key, a text, or an index, a number from
/// 0.
///
/// # Errors
///
/// A `ValueError` for an index below 0, and a `TypeError` for a step that
/// is neither.
pub(super) fn path(given: &ZendHashTable) -> Result<Vec<Given>, PhpException> {
    given
        .values()
        .map(|step| {
            if let Some(index) = step.long() {
                return index_of(index).map(Given::Index);
            }
            step.str()
                .map(|key| Given::Key(key.to_owned()))
                .ok_or_else(|| failure::type_error("a step of a path is a key or an index"))
        })
        .collect()
}

/// `given` as an index, which is a count from 0.
///
/// # Errors
///
/// A `ValueError` where it is below 0.
pub(super) fn index_of(given: i64) -> Result<usize, PhpException> {
    count(given, "an index")
}

/// `path` as the crate's steps, which borrow it.
pub(super) fn steps(path: &[Given]) -> Vec<Step<'_>> {
    path.iter()
        .map(|step| match step {
            Given::Key(key) => Step::Key(key),
            Given::Index(index) => Step::Index(*index),
        })
        .collect()
}

/// The changes to one text, each with the bytes it replaces: every byte
/// outside them stays as it is. A document's edit and a session make them.
#[php_class]
#[php(name = "Lunarlight\\Json\\Edits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Edits(pub(super) lunarlight_json::Edits);

#[php_impl]
impl Edits {
    /// The changes, in the order they are made.
    pub fn replacements(&self) -> Vec<Replacement> {
        self.0
            .replacements()
            .iter()
            .map(|replacement| Replacement {
                range: replacement.range(),
                text: replacement.text().to_owned(),
            })
            .collect()
    }

    /// Whether there is no change: the text stays as it is.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `text` with the changes made.
    ///
    /// # Errors
    ///
    /// A `JsonError` of `Reason::Range` at the first change that is not
    /// within `text`, does not start and end on a character's boundary, or
    /// overlaps one before it, which changes planned on a document never do
    /// on the text it was read from.
    #[php(sensitive(text))]
    pub fn apply(&self, text: &str) -> Result<String, PhpException> {
        self.0.apply(text).map_err(JsonError::thrown)
    }
}

/// One change: the bytes of `$range` replaced by `text()`, which may be a
/// value a caller would not see in a log. An empty range puts the text
/// between two bytes. Only `Edits` makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\Replacement")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Replacement {
    range: std::ops::Range<usize>,
    text: String,
}

#[php_impl]
impl Replacement {
    /// The bytes it replaces, `[start, end]`, of the text it was planned
    /// on.
    #[php(getter)]
    pub fn get_range(&self) -> Vec<i64> {
        span(&self.range)
    }

    /// What it puts in their place.
    pub fn text(&self) -> String {
        self.text.clone()
    }
}

/// A text edited one edit after another, each planned on the text as the
/// ones before it left it, as a document plans it: a key set after it was
/// added, or an object made and then filled. A refused edit leaves the text
/// as it was, and the session goes on.
#[php_class]
#[php(name = "Lunarlight\\Json\\Session")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Session(lunarlight_json::Session);

#[php_impl]
impl Session {
    /// A session on `text`, read and edited within `limits`, or the
    /// reader's own, and with `layout` where the text shows none. It
    /// compacts what it holds once that is more than four times what the
    /// text is, writing its text out and reading it again, unless
    /// `compaction` is false: then it holds every byte each edit wrote
    /// until it is let go of.
    ///
    /// # Errors
    ///
    /// A `JsonError` where `text` is not JSON within the limits.
    #[php(sensitive(text), defaults(compaction = true))]
    pub fn __construct(
        text: BinarySlice<u8>,
        limits: Option<&Limits>,
        layout: Option<&Layout>,
        compaction: bool,
    ) -> Result<Self, PhpException> {
        let options = options(limits, layout).compaction(compaction);
        let read = super::options::text(text.into(), &Limits::or_own(limits))
            .and_then(|text| lunarlight_json::Session::new(text, &options));
        read.map(Self).map_err(JsonError::thrown)
    }

    /// The text as the edits have left it.
    pub fn text(&self) -> String {
        self.0.text().to_owned()
    }

    /// The text as it was given.
    pub fn original(&self) -> String {
        self.0.original().to_owned()
    }

    /// Every change the session has made, as the bytes each replaces of the
    /// text as it was given: applied to it, they give `text()`.
    pub fn edits(&self) -> Edits {
        Edits(self.0.edits())
    }

    /// Replaces the value `path` names with `value`, as `Document::set()`
    /// plans it, on the text as it is now.
    ///
    /// # Errors
    ///
    /// As `Document::set()`, on the text as it is now.
    #[php(sensitive(value))]
    pub fn set(&mut self, path: &ZendHashTable, value: &NewValue) -> Result<(), PhpException> {
        let path = self::path(path)?;
        let made = self.0.set(&steps(&path), &new(&value.0));
        made.map_err(JsonError::thrown)
    }

    /// Sets the value `path` names, adding the keys on the way that are
    /// missing, as `Document::put()` plans it, on the text as it is now.
    ///
    /// # Errors
    ///
    /// As `Document::put()`, on the text as it is now.
    #[php(sensitive(value))]
    pub fn put(&mut self, path: &ZendHashTable, value: &NewValue) -> Result<(), PhpException> {
        let path = self::path(path)?;
        let made = self.0.put(&steps(&path), &new(&value.0));
        made.map_err(JsonError::thrown)
    }

    /// Adds a member of `key` and `value` to the object `path` names, as
    /// `Document::insert()` plans it, on the text as it is now.
    ///
    /// # Errors
    ///
    /// As `Document::insert()`, on the text as it is now.
    #[php(sensitive(key, value))]
    pub fn insert(
        &mut self,
        path: &ZendHashTable,
        key: &str,
        value: &NewValue,
    ) -> Result<(), PhpException> {
        let path = self::path(path)?;
        let made = self.0.insert(&steps(&path), key, &new(&value.0));
        made.map_err(JsonError::thrown)
    }

    /// Adds a member at `index` among the object's members, as
    /// `Document::insertAt()` plans it, on the text as it is now.
    ///
    /// # Errors
    ///
    /// As `Document::insertAt()`, on the text as it is now.
    #[php(sensitive(key, value))]
    pub fn insert_at(
        &mut self,
        path: &ZendHashTable,
        index: i64,
        key: &str,
        value: &NewValue,
    ) -> Result<(), PhpException> {
        let path = self::path(path)?;
        let index = index_of(index)?;
        let made = self.0.insert_at(&steps(&path), index, key, &new(&value.0));
        made.map_err(JsonError::thrown)
    }

    /// Takes out the member or element `path` names, as
    /// `Document::remove()` plans it, on the text as it is now.
    ///
    /// # Errors
    ///
    /// As `Document::remove()`, on the text as it is now.
    pub fn remove(&mut self, path: &ZendHashTable) -> Result<(), PhpException> {
        let path = self::path(path)?;
        self.0.remove(&steps(&path)).map_err(JsonError::thrown)
    }

    /// Gives the member `path` names the key `key`, as
    /// `Document::rename()` plans it, on the text as it is now.
    ///
    /// # Errors
    ///
    /// As `Document::rename()`, on the text as it is now.
    #[php(sensitive(key))]
    pub fn rename(&mut self, path: &ZendHashTable, key: &str) -> Result<(), PhpException> {
        let path = self::path(path)?;
        self.0.rename(&steps(&path), key).map_err(JsonError::thrown)
    }
}

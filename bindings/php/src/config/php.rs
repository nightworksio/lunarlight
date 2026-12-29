//! `Lunarlight\Config\Php`: a PHP file that returns an array, read without
//! running it and edited a value at a time, and the `PhpValue`s it holds.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, Zval};
use lunarlight_config::php::Value;

use super::{ConfigError, Limits, never_made};
use crate::number::count;
use crate::steps::Steps;
use crate::{enumeration, failure};

/// What a value of a PHP file's array is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhpKind {
    /// A string that says a text.
    Text,
    /// An array.
    Array,
    /// Any other expression, kept as the file writes it.
    Expression,
}

// `Array` is a type of PHP's, which `#[php_enum]` refuses as the name of a
// case.
enumeration::enumeration!(PhpKind, "Lunarlight\\Config\\PhpKind", [
    Text = "Text": "text",
    Array = "Array": "array",
    Expression = "Expression": "expression",
]);

/// A value of a PHP file's array. It may be a credential: a dump shows its
/// kind alone.
#[php_class]
#[php(name = "Lunarlight\\Config\\PhpValue")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct PhpValue(Value);

#[php_impl]
impl PhpValue {
    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The string that says `text`.
    #[php(sensitive(text))]
    pub fn text(text: &str) -> Self {
        Self(Value::Text(text.to_owned()))
    }

    /// The array of `entries`, each a list of its key and its `PhpValue`: a
    /// key that is null is one PHP gives.
    ///
    /// A value is built a level at a time, each over a copy of those within
    /// it, and copying and dropping it take a call for each level: so one
    /// whose arrays nest past `Php::MOST_DEPTH`, which no file may hold, is
    /// refused as it is built, before it is deep enough to cost time that
    /// grows with the square of its depth or to use up the stack.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an entry is no such list, and a `ConfigError`
    /// `php_too_deep` where its arrays nest past `Php::MOST_DEPTH`.
    #[php(sensitive(entries))]
    pub fn array(entries: &ZendHashTable) -> Result<Self, PhpException> {
        let entries = entries.values().map(|entry| {
            entry
                .array()
                .and_then(read)
                .ok_or_else(|| failure::type_error("an entry is a key or null, and a PhpValue"))
        });
        let value = Value::Array(entries.collect::<Result<_, _>>()?);
        value.within_depth().map_err(ConfigError::thrown)?;
        Ok(Self(value))
    }

    /// Any other expression, which is only ever kept: one written is refused.
    pub fn expression() -> Self {
        Self(Value::Expression)
    }

    /// What it is.
    #[php(getter)]
    pub fn get_kind(&self) -> PhpKind {
        match self.0 {
            Value::Text(_) => PhpKind::Text,
            Value::Array(_) => PhpKind::Array,
            Value::Expression => PhpKind::Expression,
        }
    }

    /// The text a string says, and nothing for any other kind.
    pub fn said(&self) -> Option<String> {
        match &self.0 {
            Value::Text(text) => Some(text.clone()),
            _ => None,
        }
    }

    /// The entries of an array, in the order PHP holds them: the key of each,
    /// null where it is not known before the file runs, and its value. None
    /// for any other kind.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the lists.
    pub fn entries(&self) -> Result<Vec<Vec<Zval>>, PhpException> {
        let Value::Array(entries) = &self.0 else {
            return Ok(Vec::new());
        };
        let entries = entries.iter().map(|(key, value)| {
            Ok(vec![
                key.clone().into_zval(false)?,
                Self(value.clone()).into_zval(false)?,
            ])
        });
        entries
            .collect::<ext_php_rs::error::Result<_>>()
            .map_err(PhpException::from)
    }
}

/// The key and the value of `entry`, a list of the two, or none where it is
/// another list.
fn read(entry: &ZendHashTable) -> Option<(Option<String>, Value)> {
    let key = entry.get_index(0)?;
    let key = if key.is_null() {
        None
    } else {
        Some(key.string()?)
    };
    let value = entry.get_index(1)?.extract::<ClassRef<PhpValue>>()?;
    Some((key, value.0.clone()))
}

/// A PHP file that returns an array, such as an application's settings or a
/// language's translations. It is never run: a value that is neither a string
/// nor an array is kept as written. An edit that is refused changes nothing.
#[php_class]
#[php(name = "Lunarlight\\Config\\Php")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Php(lunarlight_config::Php);

#[php_impl]
impl Php {
    /// The most arrays nest in a file that is read.
    const MOST_DEPTH: i64 = 80;

    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The PHP file `text`.
    ///
    /// # Errors
    ///
    /// A `ConfigError` for a file past `limits`, and for one that
    /// returns no array written in it, nests too deep, or is not PHP.
    #[php(sensitive(text))]
    pub fn read(text: &str, limits: Option<&Limits>) -> Result<Self, PhpException> {
        lunarlight_config::Php::read(text, Limits::or_own(limits))
            .map(Self)
            .map_err(ConfigError::thrown)
    }

    /// The file as it is: as it was read, with every change made since.
    pub fn text(&self) -> String {
        self.0.text().to_owned()
    }

    /// The file as it was read, before any change.
    pub fn original(&self) -> String {
        self.0.original().to_owned()
    }

    /// The value at `path`, the array the file returns for the empty path, or
    /// nothing where the path names nothing.
    pub fn get(&self, path: Steps<'_>) -> Option<PhpValue> {
        self.0.get(&path.all()).map(PhpValue)
    }

    /// Sets the value at `path`, which the file has, to `value`.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `no_path` where the file has no value there,
    /// `mismatch` where the path steps into one that is no array,
    /// `php_expression` for a value that holds an expression, and
    /// `php_too_deep` for one whose arrays nest past `MOST_DEPTH` with one
    /// for each step of the path.
    #[php(sensitive(value))]
    pub fn set(&mut self, path: Steps<'_>, value: &PhpValue) -> Result<(), PhpException> {
        self.0
            .set(&path.all(), &value.0)
            .map_err(ConfigError::thrown)
    }

    /// Sets the value at `path` to `value`, and adds the keys on the way that
    /// are missing.
    ///
    /// # Errors
    ///
    /// As `set()`, but for `no_path`, which only the empty path is.
    #[php(sensitive(value))]
    pub fn put(&mut self, path: Steps<'_>, value: &PhpValue) -> Result<(), PhpException> {
        self.0
            .put(&path.all(), &value.0)
            .map_err(ConfigError::thrown)
    }

    /// Adds the key `key` with `value` to the array at `path`, after its last
    /// element.
    ///
    /// # Errors
    ///
    /// As `set()`, and a `ConfigError` of kind `key_exists` where the array
    /// has `key`.
    #[php(sensitive(value))]
    pub fn insert(
        &mut self,
        path: Steps<'_>,
        key: &str,
        value: &PhpValue,
    ) -> Result<(), PhpException> {
        self.0
            .insert(&path.all(), key, &value.0)
            .map_err(ConfigError::thrown)
    }

    /// Adds the key `key` with `value` to the array at `path`, at `index`
    /// among its elements in the order the file writes them.
    /// An element after it written with no key is given the key PHP gave
    /// it where PHP would number it otherwise, so that no other key moves.
    ///
    /// # Errors
    ///
    /// As `insert()`, of kind `no_path` where `index` is past the last
    /// element, and a `ValueError` where it is below 0.
    #[php(sensitive(value))]
    pub fn insert_at(
        &mut self,
        path: Steps<'_>,
        index: i64,
        key: &str,
        value: &PhpValue,
    ) -> Result<(), PhpException> {
        let index = count(index, "an index")?;
        let inserted = self.0.insert_at(&path.all(), index, key, &value.0);
        inserted.map_err(ConfigError::thrown)
    }

    /// Takes out the element at `path`, with the comments above it where it
    /// is on lines of its own.
    /// One written with no key is taken out of a list, which closes up
    /// behind it; the elements after one written with a key keep theirs.
    ///
    /// # Errors
    ///
    /// As `set()`.
    pub fn remove(&mut self, path: Steps<'_>) -> Result<(), PhpException> {
        self.0.remove(&path.all()).map_err(ConfigError::thrown)
    }

    /// Gives the element at `path` the key `key`, in its place.
    /// An element after it written with no key is given the key PHP gave
    /// it where PHP would number it otherwise, so that no other key moves.
    ///
    /// # Errors
    ///
    /// As `set()`, and a `ConfigError` of kind `key_exists` where its array
    /// has `key`.
    pub fn rename(&mut self, path: Steps<'_>, key: &str) -> Result<(), PhpException> {
        self.0.rename(&path.all(), key).map_err(ConfigError::thrown)
    }
}

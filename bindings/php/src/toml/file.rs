//! `Lunarlight\Toml\Toml`: a TOML file read within bounds, asked for its
//! values, and edited a value at a time with every other byte of it as it
//! was.

use std::cell::RefCell;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_toml::Error;

use super::{Limits, Spelt, TomlError, Value};
use crate::failure;
use crate::number::{count, whole};
use crate::steps::Steps;
use crate::thrown::never_made;

/// A TOML file, such as a manifest or a file of settings a person wrote.
/// Each edit changes the file in place, and one that is refused changes
/// nothing. A path is a list of steps, each a key of a table or, where the
/// value is an array, an index in decimal digits from `0`. The file may
/// hold credentials, so it is reached through `text()` alone, and a dump
/// shows nothing of it.
#[php_class]
#[php(name = "Lunarlight\\Toml\\Toml")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Toml(RefCell<lunarlight_toml::Toml>);

#[php_impl]
impl Toml {
    /// The most lists and tables nest, a list or a table in no other one
    /// deep.
    const MOST_DEPTH: usize = lunarlight_toml::MOST_DEPTH;

    /// Refuses to make one: only `read()` does (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The TOML file `text`, read within `limits`, or the reader's own.
    ///
    /// # Errors
    ///
    /// A `TomlError` of `too_large` or `too_many_lines` for a file past
    /// `limits`, before anything is read, `too_deep` for lists and tables
    /// nested past `MOST_DEPTH`, and `toml` or `duplicate_key` for one a
    /// TOML reader refuses.
    #[php(sensitive(text))]
    pub fn read(text: &str, limits: Option<&Limits>) -> Result<Self, PhpException> {
        let read = lunarlight_toml::Toml::read(text, Limits::or_own(limits));
        read.map(|file| Self(RefCell::new(file)))
            .map_err(TomlError::thrown)
    }

    /// The TOML basic string `text` is written as, on one line between
    /// double quotes.
    #[php(sensitive(text))]
    pub fn quoted(text: &str) -> String {
        lunarlight_toml::quoted(text)
    }

    /// The value `word`, written without quotes, holds: a bool or an
    /// integer, and nothing for any other word.
    pub fn bare(word: &str) -> Option<Value> {
        lunarlight_toml::bare(word).map(Value)
    }

    /// What `word`, written without quotes, is where TOML spells one so,
    /// and nothing for any other word.
    pub fn spelt(word: &str) -> Option<Spelt> {
        lunarlight_toml::spelt(word).and_then(Spelt::of)
    }

    /// The file as it is: as it was read, with every change made since.
    ///
    /// # Errors
    ///
    /// None in practice (see `looked`).
    pub fn text(&self) -> Result<String, PhpException> {
        self.looked(|file| file.text().to_owned())
    }

    /// The file as it was read, before any change.
    ///
    /// # Errors
    ///
    /// None in practice (see `looked`).
    pub fn original(&self) -> Result<String, PhpException> {
        self.looked(|file| file.original().to_owned())
    }

    /// The value at `path`, the file's own table for the empty path: a
    /// table its keys in the order the file names them, an array of tables
    /// a list of its tables. Nothing where the path names nothing, or a
    /// value of no type every language reads alike.
    ///
    /// # Errors
    ///
    /// None in practice (see `looked`).
    #[php(sensitive(path))]
    pub fn get(&self, path: Steps<'_>) -> Result<Option<Value>, PhpException> {
        self.looked(|file| file.get(&path.all()).map(Value))
    }

    /// Every value the file sets that is no table and no item of an array,
    /// in the order the file sets them, each a list of its path and its
    /// `Value`, or null for one of no type every language reads alike.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the lists.
    pub fn settings(&self) -> Result<Vec<Vec<Zval>>, PhpException> {
        let settings = self.looked(|file| file.settings().collect::<Vec<_>>())?;
        let settings = settings.into_iter().map(|(path, value)| {
            Ok(vec![
                path.into_zval(false)?,
                value.map(Value).into_zval(false)?,
            ])
        });
        settings
            .collect::<ext_php_rs::error::Result<_>>()
            .map_err(PhpException::from)
    }

    /// The keys of the table at `path`, in the order the file names them,
    /// or nothing where it names no table.
    ///
    /// # Errors
    ///
    /// None in practice (see `looked`).
    #[php(sensitive(path))]
    pub fn keys(&self, path: Steps<'_>) -> Result<Option<Vec<String>>, PhpException> {
        self.looked(|file| file.keys(&path.all()))
    }

    /// How many items the array or the array of tables at `path` holds, or
    /// nothing where it names neither.
    ///
    /// # Errors
    ///
    /// None in practice (see `looked`).
    #[php(sensitive(path))]
    pub fn len(&self, path: Steps<'_>) -> Result<Option<i64>, PhpException> {
        self.looked(|file| file.len(&path.all()).map(whole))
    }

    /// The bytes the value at `path` is written in, `start` and `end`,
    /// empty at the first byte that names a table no one value writes, or
    /// nothing where the path names nothing.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    #[php(sensitive(path))]
    pub fn span(&self, path: Steps<'_>) -> Result<Option<ZBox<ZendHashTable>>, PhpException> {
        let Some(span) = self.looked(|file| file.span(&path.all()))? else {
            return Ok(None);
        };
        let mut bytes = ZendHashTable::new();
        bytes.insert("start", whole(span.start))?;
        bytes.insert("end", whole(span.end))?;
        Ok(Some(bytes))
    }

    /// Whether the file writes what `path` names as sections under
    /// headers, `true`, or on a key's line, `false`, or nothing where it
    /// names nothing.
    ///
    /// # Errors
    ///
    /// None in practice (see `looked`).
    #[php(sensitive(path))]
    pub fn sectioned(&self, path: Steps<'_>) -> Result<Option<bool>, PhpException> {
        self.looked(|file| file.sectioned(&path.all()))
    }

    /// Checks that every value the file writes without quotes is spelt as
    /// TOML spells one.
    ///
    /// # Errors
    ///
    /// A `TomlError` of `toml` at the first that is not.
    pub fn spelling(&self) -> Result<(), PhpException> {
        self.looked(lunarlight_toml::Toml::spelling)?
            .map_err(TomlError::thrown)
    }

    /// Sets the value at `path`, which the file has, to `value`.
    ///
    /// # Errors
    ///
    /// A `TomlError` of `no_path` where the file has no value there,
    /// `mismatch` where the path steps into a value of another kind,
    /// `too_deep` for a value nested past `MOST_DEPTH`, and the bounds over
    /// the file it would make.
    #[php(sensitive(path, value))]
    pub fn set(&self, path: Steps<'_>, value: &Value) -> Result<(), PhpException> {
        self.changed(|file| file.set(&path.all(), &value.0))
    }

    /// Sets the value at `path` to `value`, and adds the keys on the way
    /// that are missing.
    ///
    /// # Errors
    ///
    /// As `set()`, but for a key that is not there.
    #[php(sensitive(path, value))]
    pub fn put(&self, path: Steps<'_>, value: &Value) -> Result<(), PhpException> {
        self.changed(|file| file.put(&path.all(), &value.0))
    }

    /// Adds `key` with `value` to the table at `path`, after its last key.
    ///
    /// # Errors
    ///
    /// As `set()`, and a `TomlError` of `key_exists` where the table has
    /// `key`.
    #[php(sensitive(path, key, value))]
    pub fn insert(&self, path: Steps<'_>, key: &str, value: &Value) -> Result<(), PhpException> {
        self.changed(|file| file.insert(&path.all(), key, &value.0))
    }

    /// Adds `key` with `value` to the table at `path`, at `index` among its
    /// members in the order the file names them.
    ///
    /// # Errors
    ///
    /// As `insert()`, `no_path` where `index` is past the last member,
    /// `mismatch` where TOML has no place for a key there, and a
    /// `ValueError` where it is below 0.
    #[php(sensitive(path, key, value))]
    pub fn insert_at(
        &self,
        path: Steps<'_>,
        index: i64,
        key: &str,
        value: &Value,
    ) -> Result<(), PhpException> {
        let index = count(index, "an index")?;
        self.changed(|file| file.insert_at(&path.all(), index, key, &value.0))
    }

    /// Takes out what `path` names, with the comments above it where it is
    /// on lines of its own.
    ///
    /// # Errors
    ///
    /// As `set()`.
    #[php(sensitive(path))]
    pub fn remove(&self, path: Steps<'_>) -> Result<(), PhpException> {
        self.changed(|file| file.remove(&path.all()))
    }

    /// Gives what `path` names the key `key`, in its place.
    ///
    /// # Errors
    ///
    /// As `set()`, and a `TomlError` of `key_exists` where its table has
    /// `key`.
    #[php(sensitive(path, key))]
    pub fn rename(&self, path: Steps<'_>, key: &str) -> Result<(), PhpException> {
        self.changed(|file| file.rename(&path.all(), key))
    }

    /// Takes every key out of the table at `path`.
    ///
    /// # Errors
    ///
    /// As `set()`, `mismatch` where it names no table.
    #[php(sensitive(path))]
    pub fn clear(&self, path: Steps<'_>) -> Result<(), PhpException> {
        self.changed(|file| file.clear(&path.all()))
    }

    /// Adds `value` as the last item of the array or the array of tables at
    /// `path`, which is made where the file has none.
    ///
    /// # Errors
    ///
    /// As `put()`, `mismatch` where it names neither.
    #[php(sensitive(path, value))]
    pub fn push(&self, path: Steps<'_>, value: &Value) -> Result<(), PhpException> {
        self.changed(|file| file.push(&path.all(), &value.0))
    }

    /// Writes `comment` above what `path` names, a line of its own for each
    /// of its lines.
    ///
    /// # Errors
    ///
    /// As `set()`.
    #[php(sensitive(path, comment))]
    pub fn comment(&self, path: Steps<'_>, comment: &str) -> Result<(), PhpException> {
        self.changed(|file| file.comment(&path.all(), comment))
    }

    /// Splices the table at `from_path` of `from` in at `path`, as `from`
    /// writes it, its comments among it. `from` may be this file.
    ///
    /// # Errors
    ///
    /// As `put()`, and a `TomlError` of `no_source` or
    /// `source_mismatch` where `from_path` names no table of `from`.
    #[php(sensitive(path, from_path))]
    pub fn splice(
        &self,
        path: Steps<'_>,
        from: &Toml,
        from_path: Steps<'_>,
    ) -> Result<(), PhpException> {
        // It is read whole before this file is changed, as it may be this
        // file.
        let from = from.looked(lunarlight_toml::Toml::clone)?;
        self.changed(|file| file.splice(&path.all(), &from, &from_path.all()))
    }
}

impl Toml {
    /// What `look` answers of the file.
    ///
    /// # Errors
    ///
    /// An `Error` where the file is being changed, which it never is when
    /// PHP asks: a change runs no PHP. It is made before it is known to be
    /// needed, as a closure for it would be code no call runs.
    fn looked<T>(&self, look: impl FnOnce(&lunarlight_toml::Toml) -> T) -> Result<T, PhpException> {
        let busy = failure::failed("the file is not read", "it is being changed");
        let file = self.0.try_borrow().or(Err(busy))?;
        Ok(look(&file))
    }

    /// The file, changed by `change`, or as it was where it is refused.
    ///
    /// # Errors
    ///
    /// The `TomlError` the change is refused with, and an `Error` where the
    /// file is being read or changed, as `looked()` says.
    fn changed(
        &self,
        change: impl FnOnce(&mut lunarlight_toml::Toml) -> Result<(), Error>,
    ) -> Result<(), PhpException> {
        let busy = failure::failed("the file is not changed", "it is being read");
        let mut file = self.0.try_borrow_mut().or(Err(busy))?;
        change(&mut file).map_err(TomlError::thrown)
    }
}

//! `Lunarlight\Config\Dotenv`: an environment file as Docker Compose reads
//! it, edited a value at a time.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::{ConfigError, Limits, never_made};
use crate::thrown::made_by_factories;

/// A value of an environment file, which may be a credential: a dump shows
/// whether it refers to another and whether it inherits, and never what it
/// says.
#[php_class]
#[php(name = "Lunarlight\\Config\\DotenvValue")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct DotenvValue {
    text: String,
    refers: bool,
    inherits: bool,
}

#[php_impl]
impl DotenvValue {
    /// The value, its quotes and escapes read, and every reference as it is
    /// written.
    pub fn text(&self) -> String {
        self.text.clone()
    }

    /// Whether Compose expands a reference in it.
    #[php(getter)]
    pub fn get_refers(&self) -> bool {
        self.refers
    }

    /// Whether the file names the key alone, so Compose takes its value
    /// from the environment it runs in; its text is then empty.
    #[php(getter)]
    pub fn get_inherits(&self) -> bool {
        self.inherits
    }
}

impl DotenvValue {
    /// The crate's value, as PHP holds one.
    fn of(value: &lunarlight_config::dotenv::Value) -> Self {
        Self {
            text: value.text().to_owned(),
            refers: value.refers(),
            inherits: value.inherits(),
        }
    }
}

/// An environment file as Compose reads it, edited a value at a time, with
/// every other byte as it was. An edit that is refused changes nothing.
#[php_class]
#[php(name = "Lunarlight\\Config\\Dotenv")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Dotenv(lunarlight_config::Dotenv);

#[php_impl]
impl Dotenv {
    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The environment file `text`. A line that is no setting is kept as it is.
    ///
    /// # Errors
    ///
    /// A `ConfigError` for a file past `limits`.
    #[php(sensitive(text))]
    pub fn read(text: &str, limits: Option<&Limits>) -> Result<Self, PhpException> {
        lunarlight_config::Dotenv::read(text, Limits::or_own(limits))
            .map(Self)
            .map_err(ConfigError::thrown)
    }

    /// The file as it is: as it was read, with every change made since.
    pub fn text(&self) -> String {
        self.0.text().to_owned()
    }

    /// The value of `key`, the last where the file sets it more than once.
    pub fn get(&self, key: &str) -> Option<DotenvValue> {
        self.0.get(key).map(DotenvValue::of)
    }

    /// Every key the file sets, in its order, a key set twice twice.
    pub fn keys(&self) -> Vec<String> {
        self.0.keys().map(str::to_owned).collect()
    }

    /// Every setting, in the file's order: its key and its value.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the lists.
    pub fn settings(&self) -> Result<Vec<Vec<Zval>>, PhpException> {
        let settings = self.0.settings().map(|(key, value)| {
            Ok(vec![
                key.into_zval(false)?,
                DotenvValue::of(value).into_zval(false)?,
            ])
        });
        settings
            .collect::<ext_php_rs::error::Result<_>>()
            .map_err(PhpException::from)
    }

    /// Sets `key`, which the file sets, to `value`, where it is set last,
    /// which is the setting the program reads.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `no_path` where the file does not set it, and
    /// for a file it would make past the limits.
    #[php(sensitive(value))]
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), PhpException> {
        self.0.set(key, value).map_err(ConfigError::thrown)
    }

    /// Sets `key` to `value`, and adds it where the file does not set it.
    ///
    /// # Errors
    ///
    /// A `ConfigError` where the key cannot be written, and for a file it
    /// would make past the limits.
    #[php(sensitive(value))]
    pub fn put(&mut self, key: &str, value: &str) -> Result<(), PhpException> {
        self.0.put(key, value).map_err(ConfigError::thrown)
    }

    /// Adds `key`, which the file does not set, with `value`.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `key_exists` where the file sets it, and for a
    /// file it would make past the limits.
    #[php(sensitive(value))]
    pub fn insert(&mut self, key: &str, value: &str) -> Result<(), PhpException> {
        self.0.insert(key, value).map_err(ConfigError::thrown)
    }

    /// Takes out every line that sets `key`, so that no value a later one hid
    /// comes back.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `no_path` where the file does not set it.
    pub fn remove(&mut self, key: &str) -> Result<(), PhpException> {
        self.0.remove(key).map_err(ConfigError::thrown)
    }

    /// Takes out the last setting of `key` alone, the one that is read, and
    /// keeps every one before it: where the file sets `key` more than once,
    /// the value it hid comes back.
    ///
    /// # Errors
    ///
    /// As `remove()`.
    pub fn remove_last(&mut self, key: &str) -> Result<(), PhpException> {
        self.0.remove_last(key).map_err(ConfigError::thrown)
    }

    /// Gives every line that sets `key` the key `to`.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `no_path` where the file does not set `key`,
    /// and `key_exists` where it sets `to`.
    pub fn rename(&mut self, key: &str, to: &str) -> Result<(), PhpException> {
        self.0.rename(key, to).map_err(ConfigError::thrown)
    }
}

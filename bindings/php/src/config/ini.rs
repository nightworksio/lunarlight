//! `Lunarlight\Config\Ini`: an INI file as Qt's settings read it, edited a
//! value at a time, and the `IniValue`s it holds.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, Zval};
use lunarlight_config::ini::Value;

use super::{ConfigError, Limits, never_made};
use crate::{enumeration, failure};

/// What an INI value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IniKind {
    /// Text.
    Text,
    /// A list, each item a value of its own.
    List,
    /// Bytes, `@ByteArray(…)`.
    Bytes,
    /// A rectangle, `@Rect(…)`: its place, its width and its height.
    Rect,
    /// A size, `@Size(…)`: its width and its height.
    Size,
    /// A point, `@Point(…)`.
    Point,
    /// No value, `@Invalid()`.
    Invalid,
    /// Qt's binary stream of another type, kept as it is written.
    Kept,
}

// `List` is a word of PHP's, which `#[php_enum]` refuses as the name of a
// case.
enumeration::enumeration!(IniKind, "Lunarlight\\Config\\IniKind", [
    Text = "Text": "text",
    List = "List": "list",
    Bytes = "Bytes": "bytes",
    Rect = "Rect": "rect",
    Size = "Size": "size",
    Point = "Point": "point",
    Invalid = "Invalid": "invalid",
    Kept = "Kept": "kept",
]);

/// A value of an INI file, as Qt's settings read one. It may be a credential:
/// a dump shows its kind alone.
#[php_class]
#[php(name = "Lunarlight\\Config\\IniValue")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct IniValue(Value);

#[php_impl]
impl IniValue {
    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The text `text`.
    #[php(sensitive(text))]
    pub fn text(text: &str) -> Self {
        Self(Value::Text(text.to_owned()))
    }

    /// The list of `items`, each an `IniValue` and none a list.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an item is no `IniValue`.
    #[php(sensitive(items))]
    pub fn list(items: &ZendHashTable) -> Result<Self, PhpException> {
        let items = items.values().map(|item| {
            let item = item.extract::<ClassRef<Self>>();
            item.map(|item| item.0.clone())
                .ok_or_else(|| failure::type_error("an IniValue was expected"))
        });
        items.collect::<Result<_, _>>().map(Value::List).map(Self)
    }

    /// The bytes `bytes`.
    #[php(sensitive(bytes))]
    pub fn bytes(bytes: BinarySlice<u8>) -> Self {
        let bytes: &[u8] = bytes.into();
        Self(Value::Bytes(bytes.to_vec()))
    }

    /// The rectangle at `x`, `y` of `width` and `height`.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a number past what 32 bits hold.
    pub fn rect(x: i64, y: i64, width: i64, height: i64) -> Result<Self, PhpException> {
        let place = (within(x)?, within(y)?);
        let size = (within(width)?, within(height)?);
        Ok(Self(Value::Rect(place.0, place.1, size.0, size.1)))
    }

    /// The size of `width` and `height`.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a number past what 32 bits hold.
    pub fn size(width: i64, height: i64) -> Result<Self, PhpException> {
        Ok(Self(Value::Size(within(width)?, within(height)?)))
    }

    /// The point `x`, `y`.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a number past what 32 bits hold.
    pub fn point(x: i64, y: i64) -> Result<Self, PhpException> {
        Ok(Self(Value::Point(within(x)?, within(y)?)))
    }

    /// No value.
    pub fn invalid() -> Self {
        Self(Value::Invalid)
    }

    /// Qt's binary stream of a value of another type, the text `text` it reads
    /// as, written back as Qt writes it.
    #[php(sensitive(text))]
    pub fn kept(text: &str) -> Self {
        Self(Value::Kept(text.to_owned()))
    }

    /// What it is.
    #[php(getter)]
    pub fn get_kind(&self) -> IniKind {
        match self.0 {
            Value::Text(_) => IniKind::Text,
            Value::List(_) => IniKind::List,
            Value::Bytes(_) => IniKind::Bytes,
            Value::Rect(..) => IniKind::Rect,
            Value::Size(..) => IniKind::Size,
            Value::Point(..) => IniKind::Point,
            Value::Invalid => IniKind::Invalid,
            Value::Kept(_) => IniKind::Kept,
        }
    }

    /// The text of a text or of a stream kept, or the bytes of bytes, and
    /// nothing for any other kind.
    pub fn said(&self) -> Option<Binary<u8>> {
        match &self.0 {
            Value::Text(text) | Value::Kept(text) => Some(text.clone().into_bytes().into()),
            Value::Bytes(bytes) => Some(bytes.clone().into()),
            _ => None,
        }
    }

    /// The items of a list, and none for any other kind.
    pub fn items(&self) -> Vec<IniValue> {
        match &self.0 {
            Value::List(items) => items.iter().cloned().map(Self).collect(),
            _ => Vec::new(),
        }
    }

    /// The numbers of a rectangle, a size or a point, and none for any other
    /// kind.
    pub fn numbers(&self) -> Vec<i64> {
        let numbers = match self.0 {
            Value::Rect(x, y, width, height) => vec![x, y, width, height],
            Value::Size(first, second) | Value::Point(first, second) => vec![first, second],
            _ => Vec::new(),
        };
        numbers.into_iter().map(i64::from).collect()
    }
}

/// `number` as Qt holds one.
///
/// # Errors
///
/// A `ValueError` where it is past what 32 bits hold.
fn within(number: i64) -> Result<i32, PhpException> {
    let held = i32::try_from(number).ok();
    held.ok_or("a number of an INI value has 32 bits")
        .map_err(failure::value_error)
}

/// An INI file as Qt's settings read it, edited a value at a time, with every
/// other byte as it was. A key's groups are parted by `/`, and a key above
/// every header is in the section null. An edit that is refused changes
/// nothing.
#[php_class]
#[php(name = "Lunarlight\\Config\\Ini")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Ini(lunarlight_config::Ini);

#[php_impl]
impl Ini {
    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// Always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The INI file `text`.
    ///
    /// # Errors
    ///
    /// A `ConfigError` for a file past `limits`.
    #[php(sensitive(text))]
    pub fn read(text: &str, limits: Option<&Limits>) -> Result<Self, PhpException> {
        lunarlight_config::Ini::read(text, Limits::or_own(limits))
            .map(Self)
            .map_err(ConfigError::thrown)
    }

    /// The file as it is: as it was read, with every change made since.
    pub fn text(&self) -> String {
        self.0.text().to_owned()
    }

    /// The value of `key` in `section`, the last where the file sets it more
    /// than once.
    pub fn get(&self, section: Option<&str>, key: &str) -> Option<IniValue> {
        self.0.get(section, key).cloned().map(IniValue)
    }

    /// The name of every section header, in the file's order, a section
    /// written twice twice, and null for `General`. The keys above every
    /// header are in no section, and no header names them.
    pub fn sections(&self) -> Vec<Option<String>> {
        let sections = self.0.sections();
        sections.map(|section| section.map(str::to_owned)).collect()
    }

    /// Every setting, in the file's order: its section, its key and its value.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the lists.
    pub fn settings(&self) -> Result<Vec<Vec<Zval>>, PhpException> {
        let settings = self.0.settings().map(|(section, key, value)| {
            Ok(vec![
                section.into_zval(false)?,
                key.into_zval(false)?,
                IniValue(value.clone()).into_zval(false)?,
            ])
        });
        settings
            .collect::<ext_php_rs::error::Result<_>>()
            .map_err(PhpException::from)
    }

    /// Sets `key` in `section`, or in none where it is null, which the file
    /// sets, to `value`, where it is set last, which is the setting the
    /// program reads.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `no_path` where the file does not set it, and
    /// for a file it would make past the limits.
    #[php(sensitive(value))]
    pub fn set(
        &mut self,
        section: Option<&str>,
        key: &str,
        value: &IniValue,
    ) -> Result<(), PhpException> {
        self.0
            .set(section, key, &value.0)
            .map_err(ConfigError::thrown)
    }

    /// Sets `key` in `section`, or in none where it is null, to `value`, and
    /// adds it where the file does not set it.
    ///
    /// # Errors
    ///
    /// A `ConfigError` where the key cannot be written, and for a file it
    /// would make past the limits.
    #[php(sensitive(value))]
    pub fn put(
        &mut self,
        section: Option<&str>,
        key: &str,
        value: &IniValue,
    ) -> Result<(), PhpException> {
        self.0
            .put(section, key, &value.0)
            .map_err(ConfigError::thrown)
    }

    /// Adds `key` in `section`, or in none where it is null, which the file
    /// does not set, with `value`.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `key_exists` where the file sets it, and for a
    /// file it would make past the limits.
    #[php(sensitive(value))]
    pub fn insert(
        &mut self,
        section: Option<&str>,
        key: &str,
        value: &IniValue,
    ) -> Result<(), PhpException> {
        self.0
            .insert(section, key, &value.0)
            .map_err(ConfigError::thrown)
    }

    /// Takes out every line that sets `key` in `section`, or in none where it
    /// is null, so that no value a later one hid comes back.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `no_path` where the file does not set it.
    pub fn remove(&mut self, section: Option<&str>, key: &str) -> Result<(), PhpException> {
        self.0.remove(section, key).map_err(ConfigError::thrown)
    }

    /// Gives every line that sets `key` in `section`, or in none where it is
    /// null, the key `to`.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `no_path` where the file does not set `key`,
    /// and `key_exists` where it sets `to`.
    pub fn rename(
        &mut self,
        section: Option<&str>,
        key: &str,
        to: &str,
    ) -> Result<(), PhpException> {
        self.0.rename(section, key, to).map_err(ConfigError::thrown)
    }
}

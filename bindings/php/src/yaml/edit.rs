//! `Lunarlight\Yaml\Edit`: a text edited at a path, over the crate's
//! `edit`.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_yaml::Error;
use lunarlight_yaml::edit::Scalar;

use super::{Options, YamlError, utf8};
use crate::failure;
use crate::number::count;
use crate::thrown::made_by_factories;

/// A scalar of a text set at a path, and an item of a sequence added or
/// taken out, with every other byte of the text as
/// it was, comments and blank lines among them, as the crate sets one. A
/// path is a list of steps, each a key of a mapping or, where the value is
/// a sequence, an index in decimal digits from 0. Its methods are static,
/// and nothing makes one.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Edit")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Edit;

#[php_impl]
impl Edit {
    /// `text` with the scalar `path` names written as `value`, `null`, a
    /// bool, an int or a string, in the style the old one was written in
    /// where that style holds it, a block after `|` or `>` among them. A
    /// string is quoted where the readers `Options::$quoting` names would
    /// read it as anything else.
    ///
    /// # Errors
    ///
    /// A `YamlError` for whatever `Yaml::read()` refuses the text for;
    /// `Reason::NoPath` where a key or an index on the path is not there,
    /// `Reason::Mismatch` where it steps into a scalar or names an item by
    /// what is no index, `Reason::NotScalar` where it names a sequence or a
    /// mapping, and `Reason::Shared` where it reaches its value through an
    /// alias or an anchor; and the bounds over the text that would be
    /// written. A `TypeError` where a step is no string, or `value` is
    /// none of those; a `ValueError` where a step or `value` is not UTF-8.
    #[php(sensitive(text, path, value))]
    pub fn set(
        text: BinarySlice<u8>,
        path: &ZendHashTable,
        value: &Zval,
        options: Option<&Options>,
    ) -> Result<String, PhpException> {
        edited(
            text.into(),
            path,
            value,
            options,
            lunarlight_yaml::edit::set,
        )
    }

    /// `text` with the scalar `path` names written as `value`, as `set()`
    /// writes it, and with the keys on the way that a block mapping does
    /// not have added, each in a line of its own after the mapping's last
    /// member. A text that holds no document is an empty mapping.
    ///
    /// # Errors
    ///
    /// As `set()`, but for a key that is not there; `Reason::Flow` where
    /// the key would be added to a flow mapping, and `Reason::NoPath` where
    /// an index is not there.
    #[php(sensitive(text, path, value))]
    pub fn put(
        text: BinarySlice<u8>,
        path: &ZendHashTable,
        value: &Zval,
        options: Option<&Options>,
    ) -> Result<String, PhpException> {
        edited(
            text.into(),
            path,
            value,
            options,
            lunarlight_yaml::edit::put,
        )
    }

    /// `text` with `value` added as an item after the last of the sequence
    /// at `path`, a line of its own or in the brackets the others stand in.
    ///
    /// # Errors
    ///
    /// As `set()`, but `Reason::Mismatch` where `path` names no sequence,
    /// and `Reason::Layout` where the item cannot be written there with
    /// every other value as it is.
    #[php(sensitive(text, path, value))]
    pub fn push(
        text: BinarySlice<u8>,
        path: &ZendHashTable,
        value: &Zval,
        options: Option<&Options>,
    ) -> Result<String, PhpException> {
        edited(
            text.into(),
            path,
            value,
            options,
            lunarlight_yaml::edit::push,
        )
    }

    /// `text` with `value` added to the sequence at `path` as its item at
    /// `index`, from 0, before the one that has it.
    ///
    /// # Errors
    ///
    /// As `push()`, `Reason::NoPath` where `index` is past the end, and a
    /// `ValueError` where it is below zero.
    #[php(sensitive(text, path, value))]
    pub fn insert_at(
        text: BinarySlice<u8>,
        path: &ZendHashTable,
        index: i64,
        value: &Zval,
        options: Option<&Options>,
    ) -> Result<String, PhpException> {
        let index = count(index, "an index")?;
        edited(
            text.into(),
            path,
            value,
            options,
            |text, path, value, options| {
                lunarlight_yaml::edit::insert_at(text, path, index, value, options)
            },
        )
    }

    /// `text` without the item at `index`, from 0, of the sequence at
    /// `path`, whatever it is. The comments around it stay.
    ///
    /// # Errors
    ///
    /// As `insertAt()`, and `Reason::Shared` where the item holds an
    /// anchor.
    #[php(sensitive(text, path))]
    pub fn remove_at(
        text: BinarySlice<u8>,
        path: &ZendHashTable,
        index: i64,
        options: Option<&Options>,
    ) -> Result<String, PhpException> {
        let index = count(index, "an index")?;
        let text = utf8(text.into())?;
        lunarlight_yaml::edit::remove_at(text, &steps(path)?, index, &Options::read(options))
            .map_err(YamlError::thrown)
    }
}

/// `text` edited by `edit` at `path` to `value`, as PHP hands each over.
///
/// # Errors
///
/// As `Edit::set()` says.
fn edited(
    text: &[u8],
    path: &ZendHashTable,
    value: &Zval,
    options: Option<&Options>,
    edit: impl FnOnce(&str, &[&str], Scalar<'_>, &lunarlight_yaml::Options) -> Result<String, Error>,
) -> Result<String, PhpException> {
    let text = utf8(text)?;
    let steps = steps(path)?;
    let scalar = scalar(value)?;
    edit(text, &steps, scalar, &Options::read(options)).map_err(YamlError::thrown)
}

/// The steps of `path`, as text.
///
/// # Errors
///
/// A `TypeError` where a step is no string, and a `ValueError` where one is
/// not UTF-8.
fn steps(path: &ZendHashTable) -> Result<Vec<&str>, PhpException> {
    path.values()
        .map(|step| {
            let step = step
                .zend_str()
                .ok_or_else(|| failure::type_error("a step is a string"))?;
            step.as_str()
                .map_err(|_| failure::value_error("a step is UTF-8"))
        })
        .collect()
}

/// `value` as the scalar an edit writes.
///
/// # Errors
///
/// A `TypeError` where it is no null, bool, int or string, and a
/// `ValueError` where it is a string that is not UTF-8.
fn scalar(value: &Zval) -> Result<Scalar<'_>, PhpException> {
    if value.is_null() {
        return Ok(Scalar::Null);
    }
    if let Some(flag) = value.bool() {
        return Ok(Scalar::Bool(flag));
    }
    if let Some(integer) = value.long() {
        return Ok(Scalar::Integer(integer));
    }
    let text = value
        .zend_str()
        .ok_or_else(|| failure::type_error("a value is null, a bool, an int or a string"))?;
    let text = text
        .as_str()
        .map_err(|_| failure::value_error("a value is UTF-8"))?;
    Ok(Scalar::Text(text))
}

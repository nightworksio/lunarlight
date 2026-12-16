//! `Lunarlight\Yaml\…`: YAML a stranger wrote, read within bounds into
//! the values the core schema of YAML 1.2 says it holds, and a scalar of a
//! file of settings set with every other byte of it as it was, over the
//! crate.
//!
//! A text is UTF-8, as the crate reads one: a text that is not is refused
//! as `Reason::Syntax` at the first byte that is no part of a character,
//! on the line an editor shows it on. A refusal holds the reason, the byte
//! and its line and the bound passed, and nothing of the text.

mod error;
mod node;
mod options;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_yaml::edit::Scalar;
use lunarlight_yaml::{Error, Kind};

pub(crate) use error::{Reason, YamlError};
pub(crate) use node::{Document, Key, Mapping, Node, Sequence};
pub(crate) use options::{Limits, MergeKeys, Options};

use crate::cases;
use crate::failure;
use crate::thrown::made_by_factories;

/// How a text value is written, by the word every language spells it
/// with.
#[php_enum]
#[php(name = "Lunarlight\\Yaml\\Style")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Without quotes.
    #[php(value = "plain")]
    Plain,
    /// Between `'`.
    #[php(value = "single")]
    Single,
    /// Between `"`.
    #[php(value = "double")]
    Double,
    /// A block that keeps its line ends, after `|`.
    #[php(value = "literal")]
    Literal,
    /// A block that folds its lines, after `>`.
    #[php(value = "folded")]
    Folded,
}

impl Style {
    /// The case of the crate's style, or none for one PHP has no case for
    /// yet: the crate's styles may grow.
    fn of(style: lunarlight_yaml::Style) -> Option<Self> {
        let cases = [
            (lunarlight_yaml::Style::Plain, Self::Plain),
            (lunarlight_yaml::Style::Single, Self::Single),
            (lunarlight_yaml::Style::Double, Self::Double),
            (lunarlight_yaml::Style::Literal, Self::Literal),
            (lunarlight_yaml::Style::Folded, Self::Folded),
        ];
        let case = cases.into_iter().find(|(read, _)| *read == style);
        case.map(|(_, case)| case)
    }
}

/// YAML read as the crate reads it: the same values, at the same bytes,
/// and the same refusals by the same names. Its methods are static, and
/// nothing makes one.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Yaml")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Yaml;

#[php_impl]
impl Yaml {
    /// The one document `text` holds, read within `options`, or the
    /// reader's own.
    ///
    /// # Errors
    ///
    /// A `YamlError`: `Reason::TooLarge` for a text longer than the
    /// options allow, before anything is read; `Reason::Syntax` for one
    /// that is not YAML, `Reason::Empty` for one that holds no document
    /// and `Reason::Documents` at the second document of one that holds
    /// more; and the reason of the first value or key it does not take, or
    /// that passes a bound, each alias counted as the value it names.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>, options: Option<&Options>) -> PhpResult<Document> {
        let text = utf8(text.into())?;
        let read = lunarlight_yaml::read(text, &Options::read(options));
        read.map(Document::of).map_err(YamlError::thrown)
    }

    /// Every document `text` holds, in order: none for a text that is
    /// empty, or comments alone. The bounds are those of the whole text.
    ///
    /// # Errors
    ///
    /// As `read()`, but for `Reason::Empty` and `Reason::Documents`, which
    /// a stream is never refused with.
    #[php(sensitive(text))]
    pub fn read_all(text: BinarySlice<u8>, options: Option<&Options>) -> PhpResult<Vec<Document>> {
        let text = utf8(text.into())?;
        let read = lunarlight_yaml::read_all(text, &Options::read(options));
        let documents = read.map_err(YamlError::thrown)?;
        Ok(documents.into_iter().map(Document::of).collect())
    }
}

/// A scalar of a text set at a path, with every other byte of the text as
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
    /// where that style holds it.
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
    ) -> PhpResult<String> {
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
    ) -> PhpResult<String> {
        edited(
            text.into(),
            path,
            value,
            options,
            lunarlight_yaml::edit::put,
        )
    }
}

/// How the crate edits a text: `edit::set` or `edit::put`.
type Editing = fn(&str, &[&str], Scalar<'_>, &lunarlight_yaml::Options) -> Result<String, Error>;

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
    edit: Editing,
) -> PhpResult<String> {
    let text = utf8(text)?;
    let steps = path
        .values()
        .map(|step| {
            let step = step
                .zend_str()
                .ok_or_else(|| failure::type_error("a step is a string"))?;
            step.as_str()
                .map_err(|_| failure::value_error("a step is UTF-8"))
        })
        .collect::<PhpResult<Vec<&str>>>()?;
    let scalar = scalar(value)?;
    edit(text, &steps, scalar, &Options::read(options)).map_err(YamlError::thrown)
}

/// `value` as the scalar an edit writes.
///
/// # Errors
///
/// A `TypeError` where it is no null, bool, int or string, and a
/// `ValueError` where it is a string that is not UTF-8.
fn scalar(value: &Zval) -> PhpResult<Scalar<'_>> {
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

/// `bytes` as the text they are.
///
/// # Errors
///
/// A `YamlError` of `Reason::Syntax` at the first byte that is no part of
/// a character.
fn utf8(bytes: &[u8]) -> PhpResult<&str> {
    std::str::from_utf8(bytes).map_err(|error| {
        YamlError::thrown(Error::in_bytes(Kind::Syntax, bytes, error.valid_up_to()))
    })
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Style>()
        .enumeration::<MergeKeys>()
        .class::<YamlError>()
        .class::<Limits>()
        .class::<Options>()
        .class::<Document>()
        .class::<Node>()
        .class::<Sequence>()
        .class::<Mapping>()
        .class::<Key>()
        .class::<Yaml>()
        .class::<Edit>()
}

/// `Reason`, whose case `Empty` is a word of PHP's, which `#[php_enum]`
/// refuses: its cases are registered by their names.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::register::<Reason>(Vec::new())
}

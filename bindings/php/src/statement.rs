//! `Lunarlight\Native\Statement\…`: reading the statement files a bank
//! exports, over `lunarlight-statement`.
//!
//! The Composer package `nightworksio/lunarlight-statement` hands its work
//! to these classes where the extension carries the component. They are the
//! Rust API in the style of the other packages:
//!
//! - `Format::detect($bytes)` names the format of a file,
//!   `Format::names()` every format there is, and `Format::named($name)`
//!   takes a name and refuses one there is not;
//! - `Reader::read($bytes, $options, $format)` reads every statement of a
//!   file, as the format it is detected to be where none is named, held to
//!   the `Options` it is given;
//! - a `Statement` is the model as it is written in every language
//!   (`toArray()`), and `check()` is its self-check.
//!
//! A file that cannot be read is an `Unreadable`, with its kind, the name it
//! has in every language, and it says nothing the file holds. A statement
//! that does not add up was read, so it is no failure: `check()` answers it
//! as a verdict, as the crate's `check` and every other language do.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use ext_php_rs::zend::ce;
use lunarlight_statement::{Error, NoSuchFormat};

use crate::{failure, json};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<Format>()
        .class::<Options>()
        .class::<Reader>()
        .class::<Statement>()
}

/// The formats this component reads, by the name each has in every
/// language.
#[php_class]
#[php(name = "Lunarlight\\Native\\Statement\\Format")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Format;

#[php_impl]
impl Format {
    /// The name of every format, in the order `detect` tries them.
    pub fn names() -> Vec<&'static str> {
        lunarlight_statement::Format::ALL
            .iter()
            .map(|format| format.name())
            .collect()
    }

    /// The format `name` names, as its name, for a caller that is handed a
    /// format by its name.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a format there is not, in the words every
    /// language refuses it in.
    pub fn named(name: &str) -> PhpResult<&'static str> {
        known(name).map(lunarlight_statement::Format::name)
    }

    /// The format `bytes` are written in, without reading them whole, or
    /// null where they are in none.
    #[php(sensitive(bytes))]
    pub fn detect(bytes: BinarySlice<u8>) -> Option<&'static str> {
        lunarlight_statement::detect(bytes.into()).map(lunarlight_statement::Format::name)
    }
}

/// What a reader is told besides the file: the year it is read in, which
/// settles a two-digit year, and the ceilings the file is held to.
#[php_class]
#[php(name = "Lunarlight\\Native\\Statement\\Options")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Options(lunarlight_statement::Options);

#[php_impl]
impl Options {
    /// The options of a file read in `year`, with the ceilings `ceilings`
    /// lowers or raises by name: `bytes`, `line`, `lines`, `field`, `entries`
    /// and `depth`.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a year outside what a reader reads, a ceiling that
    /// is not a whole number of zero or more, or one there is not.
    pub fn __construct(year: i64, ceilings: Option<&ZendHashTable>) -> PhpResult<Self> {
        let year =
            i16::try_from(year).map_err(|_| wrong("the year is outside what a reader reads"))?;
        let mut options = lunarlight_statement::Options::in_year(year);
        for (name, value) in ceilings.into_iter().flat_map(ZendHashTable::iter) {
            let limit = value
                .long()
                .and_then(|limit| usize::try_from(limit).ok())
                .ok_or_else(|| wrong("a ceiling is a whole number of zero or more"))?;
            options
                .ceilings
                .set(&name.to_string(), limit)
                .map_err(|refused| wrong(&refused.to_string()))?;
        }
        Ok(Self(options))
    }
}

fn wrong(message: &str) -> PhpException {
    PhpException::new(message.to_owned(), 0, ce::value_error())
}

/// The format `name` names, or the `ValueError` that refuses it.
fn known(name: &str) -> PhpResult<lunarlight_statement::Format> {
    name.parse()
        .map_err(|refused: NoSuchFormat| wrong(&refused.to_string()))
}

/// Reads a bank's export.
#[php_class]
#[php(name = "Lunarlight\\Native\\Statement\\Reader")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Reader;

#[php_impl]
impl Reader {
    /// Every statement of `bytes`, read as `format`, or as the format they
    /// are detected to be where it is null.
    ///
    /// # Errors
    ///
    /// An `Unreadable` of the kind of the error, and a `ValueError` for a
    /// format there is not.
    #[php(sensitive(bytes))]
    pub fn read(
        bytes: BinarySlice<u8>,
        options: &Options,
        format: Option<&str>,
    ) -> PhpResult<Vec<Statement>> {
        let bytes: &[u8] = bytes.into();
        let read = match format {
            Some(name) => known(name)?.read(bytes, &options.0),
            None => lunarlight_statement::read(bytes, &options.0).map(|(_, statements)| statements),
        };
        read.map(|statements| statements.into_iter().map(Statement).collect())
            .map_err(|error| unreadable(&error))
    }
}

/// One statement of a file.
#[php_class]
#[php(name = "Lunarlight\\Native\\Statement\\Statement")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Statement(lunarlight_statement::Statement);

#[php_impl]
impl Statement {
    /// The statement as the model writes it in every language, with every
    /// key present: an account, a period, balances and entries, each a map.
    ///
    /// # Errors
    ///
    /// An `Error` where the statement cannot be written, which is never
    /// answered as `null`.
    pub fn to_array(&self) -> PhpResult<Zval> {
        json::php(&serde_json::to_value(&self.0).map_err(unwritten)?)
    }

    /// The statement as JSON, as every language writes it. Unlike
    /// `toArray()`, it tells an empty object from an empty list.
    ///
    /// # Errors
    ///
    /// An `Error` where the statement cannot be written, which is never
    /// answered as an empty text.
    pub fn to_json(&self) -> PhpResult<String> {
        serde_json::to_string(&self.0).map_err(unwritten)
    }

    /// Checks that the opening balance plus every entry is the closing
    /// balance: `'balanced'`, `['unchecked' => <why>]` where there is
    /// nothing to check against, or `['unbalanced' => ['difference' =>
    /// ['minor' => …, 'currency' => …]]]` where they do not add up, the
    /// difference being what would have to be added to the entries.
    ///
    /// A statement that does not add up is an answer of the check and no
    /// failure: the file was read whole, and one statement of it may be
    /// unbalanced beside others that are not.
    ///
    /// # Errors
    ///
    /// An `Error` where the verdict cannot be written.
    pub fn check(&self) -> PhpResult<Zval> {
        let verdict = match self.0.check() {
            Ok(verdict) => serde_json::to_value(verdict),
            Err(unbalanced) => serde_json::to_value(unbalanced)
                .map(|unbalanced| serde_json::json!({ "unbalanced": unbalanced })),
        };
        json::php(&verdict.map_err(unwritten)?)
    }
}

/// That a statement or its verdict could not be written, which the model
/// gives no cause for.
fn unwritten(error: serde_json::Error) -> PhpException {
    failure::failed("the statement cannot be written", error)
}

/// A file that cannot be read, with its `kind`, such as `malformed`. It says
/// where, and never what.
pub(crate) const UNREADABLE: failure::Exception = failure::Exception {
    name: "Lunarlight\\Native\\Statement\\Unreadable",
    fields: &["kind"],
};

fn unreadable(error: &Error) -> PhpException {
    match error.kind().into_zval(false) {
        Ok(kind) => UNREADABLE.thrown(&error.to_string(), vec![kind]),
        Err(failed) => failed.into(),
    }
}

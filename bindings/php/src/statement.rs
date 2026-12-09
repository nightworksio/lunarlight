//! `Lunarlight\Native\Statement\…`: reading the statement files a bank
//! exports, over the bridge's `statement`.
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
use lunarlight_bridge::Failure;
use lunarlight_bridge::statement as bridge;
use serde_json::{Map, Value, json};

use crate::failure::refused;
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
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers a list of names.
    pub fn names() -> PhpResult<Vec<String>> {
        serde_json::from_str(&bridge::formats()).map_err(json::unreadable)
    }

    /// The format `name` names, as its name, for a caller that is handed a
    /// format by its name.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a format there is not, in the words every
    /// language refuses it in.
    pub fn named(name: &str) -> PhpResult<String> {
        bridge::format(name).map_err(|failure| refused(&failure))
    }

    /// The format `bytes` are written in, without reading them whole, or
    /// null where they are in none.
    #[php(sensitive(bytes))]
    pub fn detect(bytes: BinarySlice<u8>) -> Option<String> {
        bridge::detect(bytes.into())
    }
}

/// What a reader is told besides the file: the year it is read in, which
/// settles a two-digit year, and the ceilings the file is held to.
#[php_class]
#[php(name = "Lunarlight\\Native\\Statement\\Options")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Options {
    year: i64,
    /// The ceilings that are lowered or raised, by name, each a whole
    /// number or `null` for a value that is none.
    ceilings: Map<String, Value>,
}

#[php_impl]
impl Options {
    /// The options of a file read in `year`, with the ceilings `ceilings`
    /// lowers or raises by name: `bytes`, `line`, `lines`, `field`, `entries`
    /// and `depth`.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a year outside what a reader reads, a ceiling that
    /// is not a whole number of zero or more, or one there is not, each in
    /// the crate's words, which every language refuses them in.
    pub fn __construct(year: i64, ceilings: Option<&ZendHashTable>) -> PhpResult<Self> {
        let check = |options: &Value| {
            bridge::check_options(&options.to_string()).map_err(|failure| refused(&failure))
        };
        check(&json!({ "year": year }))?;
        let mut given = Map::new();
        // Each ceiling is checked alone, in the order it is given, so the
        // first that is refused is the one named.
        for (name, value) in ceilings.into_iter().flat_map(ZendHashTable::iter) {
            let (name, limit) = (name.to_string(), json!(value.long()));
            check(&json!({ "year": year, "ceilings": { name.as_str(): limit } }))?;
            given.insert(name, limit);
        }
        Ok(Self {
            year,
            ceilings: given,
        })
    }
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
        let mut request = json!({ "year": options.year, "ceilings": options.ceilings });
        if let (Some(format), Value::Object(fields)) = (format, &mut request) {
            fields.insert("format".to_owned(), json!(format));
        }
        let read = bridge::read_statements(bytes.into(), &request.to_string())
            .map_err(|failure| unreadable(&failure))?;
        let mut read = json::read(&read)?;
        let mut take = |name: &str| match read.get_mut(name).map(Value::take) {
            Some(Value::Array(items)) => items,
            _ => Vec::new(),
        };
        let (statements, checks) = (take("statements"), take("checks"));
        Ok(statements
            .into_iter()
            .zip(checks)
            .map(|(statement, check)| Statement { statement, check })
            .collect())
    }
}

/// One statement of a file.
#[php_class]
#[php(name = "Lunarlight\\Native\\Statement\\Statement")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Statement {
    /// The statement as the model writes it in every language.
    statement: Value,
    /// Its self-check, as the bridge wrote it beside it.
    check: Value,
}

#[php_impl]
impl Statement {
    /// The statement as the model writes it in every language, with every
    /// key present: an account, a period, balances and entries, each a map.
    ///
    /// # Errors
    ///
    /// An `Error` where the statement cannot be given to PHP, which is
    /// never answered as `null`.
    pub fn to_array(&self) -> PhpResult<Zval> {
        json::php(&self.statement)
    }

    /// The statement as JSON, as every language writes it. Unlike
    /// `toArray()`, it tells an empty object from an empty list.
    pub fn to_json(&self) -> String {
        self.statement.to_string()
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
    /// An `Error` where the verdict cannot be given to PHP.
    pub fn check(&self) -> PhpResult<Zval> {
        json::php(&self.check)
    }
}

/// A file that cannot be read, with its `kind`, such as `malformed`. It says
/// where, and never what.
pub(crate) const UNREADABLE: failure::Exception = failure::Exception {
    name: "Lunarlight\\Native\\Statement\\Unreadable",
    fields: &["kind"],
};

/// The `Unreadable` of a file the bridge could not read, and the
/// `ValueError` of a format there is not.
fn unreadable(failure: &Failure) -> PhpException {
    if failure.kind == Failure::REQUEST {
        return refused(failure);
    }
    match failure.kind.into_zval(false) {
        Ok(kind) => UNREADABLE.thrown(&failure.message, vec![kind]),
        Err(failed) => failed.into(),
    }
}

//! `Lunarlight\Statement\…`: reading the statement files a bank exports,
//! over the bridge's `statement`.
//!
//! The classes are the API every language has:
//!
//! - `Format` is an enum of the formats, by the name each has in every
//!   language: `Format::detect($bytes)` names the format of a file, and
//!   `Format::named($name)` takes a name and refuses one there is not in
//!   the words every language refuses it in;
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

mod format;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::statement as bridge;
use serde_json::{Map, Value, json};

use crate::bridged;
use crate::entries::unexpected_value_exception;
use crate::failure::refused;
use crate::thrown::{Made, made_by_factories};

pub(crate) use format::{Format, startup};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<Options>()
        .class::<Reader>()
        .class::<Statement>()
        .class::<Unreadable>()
}

/// What a reader is told besides the file: the year it is read in, which
/// settles a two-digit year, and the limits the file is held to.
#[php_class]
#[php(name = "Lunarlight\\Statement\\Options")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Options {
    year: i64,
    /// The limits that are lowered or raised, by name, each a whole
    /// number.
    limits: Map<String, Value>,
}

#[php_impl]
impl Options {
    /// The options of a file read in `year`, with the limits `limits`
    /// lowers or raises by name: `bytes`, `line`, `lines`, `field`, `entries`
    /// and `depth`.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a year outside what a reader reads, a limit that
    /// is not a whole number of zero or more, or one there is not, each in
    /// the crate's words, which every language refuses them in.
    #[php(sensitive(limits))]
    pub fn __construct(year: i64, limits: Option<&ZendHashTable>) -> PhpResult<Self> {
        let check = |options: &Value| {
            bridge::check_options(&options.to_string()).map_err(|failure| refused(&failure))
        };
        check(&json!({ "year": year }))?;
        let mut given = Map::new();
        // Each limit is checked alone, in the order it is given, so the
        // first that is refused is the one named.
        for (name, value) in limits.into_iter().flat_map(ZendHashTable::iter) {
            let (name, limit) = (name.to_string(), json!(value.long()));
            check(&json!({ "year": year, "limits": { name.as_str(): limit } }))?;
            given.insert(name, limit);
        }
        Ok(Self {
            year,
            limits: given,
        })
    }

    /// The year the file is read in.
    #[php(getter)]
    pub fn get_year(&self) -> i64 {
        self.year
    }

    /// The limits that are lowered or raised, by name; the rest are the
    /// reader's own.
    #[php(getter)]
    pub fn get_limits(&self) -> PhpResult<Zval> {
        bridged::php(&Value::Object(self.limits.clone()))
    }
}

/// Reads a bank's export.
#[php_class]
#[php(name = "Lunarlight\\Statement\\Reader")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Reader;

#[php_impl]
impl Reader {
    /// Every statement of `bytes`, read as `format`, or as the format they
    /// are detected to be where it is null.
    ///
    /// # Errors
    ///
    /// An `Unreadable` of the kind of the error.
    #[php(sensitive(bytes))]
    pub fn read(
        bytes: BinarySlice<u8>,
        options: &Options,
        format: Option<Format>,
    ) -> PhpResult<Vec<Statement>> {
        let mut request = json!({ "year": options.year, "limits": options.limits });
        if let (Some(format), Value::Object(fields)) = (format, &mut request) {
            fields.insert("format".to_owned(), json!(<&str>::from(format)));
        }
        let read = bridge::read_statements(bytes.into(), &request.to_string())
            .map_err(|failure| Unreadable::thrown(&failure))?;
        let mut read = bridged::read(&read)?;
        let mut take = |name: &str| {
            read.get_mut(name)
                .and_then(Value::as_array_mut)
                .map(std::mem::take)
                .unwrap_or_default()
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
#[php(name = "Lunarlight\\Statement\\Statement")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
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
        bridged::php(&self.statement)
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
        bridged::php(&self.check)
    }
}

/// A file that cannot be read, with its `kind`, such as `malformed`. It says
/// where, and never what. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Statement\\Unreadable")]
#[php(extends(ce = unexpected_value_exception, stub = "\\UnexpectedValueException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Unreadable {
    kind: &'static str,
}

#[php_impl]
impl Unreadable {
    /// The name of the refusal in every language, such as `malformed`.
    #[php(getter)]
    pub fn get_kind(&self) -> &'static str {
        self.kind
    }
}

impl Unreadable {
    /// The `Unreadable` of a file the bridge could not read, in its words.
    fn thrown(failure: &Failure) -> PhpException {
        Made::new(Self { kind: failure.kind }, failure.message.clone()).thrown()
    }
}

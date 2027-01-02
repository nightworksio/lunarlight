//! `Lunarlight\Statement\…`: reading the statement files a bank exports,
//! as the crate reads them.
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
use lunarlight_statement::{Limits, Options as Read};
use serde_json::{Value, json};

use crate::decoded;
use crate::entries::unexpected_value_exception;
use crate::failure::{unmet, value_error};
use crate::identity::Classes;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

pub(crate) use format::{Format, startup};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<Options>()
        .identity_class::<Reader>()
        .identity_class::<Statement>()
        .identity_class::<Unreadable>()
}

/// What a reader is told besides the file: the year it is read in, which
/// settles a two-digit year, and the limits the file is held to.
#[php_class]
#[php(name = "Lunarlight\\Statement\\Options")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Options {
    year: i64,
    /// What the crate's reader is handed.
    read: Read,
    /// Every limit, by name, each a whole number: the reader's own where
    /// the caller left it out, in the order the reader names them.
    limits: Vec<(&'static str, i64)>,
}

/// The reader's own limits, by name: what a limit a caller leaves out is.
const LIMITS: [(&str, i64); 8] = [
    ("bytes", 16 * 1024 * 1024),
    ("line", 65_536),
    ("lines", 100_000),
    ("field", 16_384),
    ("cells", 16_384),
    ("file_cells", 1_048_576),
    ("entries", 20_000),
    ("depth", 64),
];

#[php_impl]
impl Options {
    /// The earliest year a reader reads in.
    const EARLIEST_YEAR: i64 = -32_768;

    /// The latest year a reader reads in.
    const LATEST_YEAR: i64 = 32_767;

    /// The options of a file read in `year`, with the limits `limits`
    /// lowers or raises by name: `bytes`, `line`, `lines`, `field`,
    /// `cells`, `file_cells`, `entries` and `depth`.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a year outside what a reader reads, a limit that
    /// is not a whole number of zero or more, or one there is not, each in
    /// the crate's words, which every language refuses them in.
    #[php(sensitive(limits))]
    pub fn __construct(year: i64, limits: Option<&ZendHashTable>) -> Result<Self, PhpException> {
        let refused = |refusal: &dyn std::fmt::Display| value_error(refusal.to_string());
        // The year is looked at first, and then each limit alone, its value
        // before its name, in the order it is given, so the first that is
        // refused is the one named, as every language names it.
        let mut read = Read::in_given_year(Some(year)).map_err(|refusal| refused(&refusal))?;
        let mut given = LIMITS.to_vec();
        for (name, value) in limits.into_iter().flat_map(ZendHashTable::iter) {
            let (name, whole) = (name.to_string(), value.long());
            let limit = Limits::limit(whole).map_err(|refusal| refused(&refusal))?;
            read.limits
                .set(&name, limit)
                .map_err(|refusal| refused(&refusal))?;
            // A limit the crate set is one of its eight names, and a whole
            // number, so both are found.
            let kept = given.iter_mut().find(|(known, _)| *known == name);
            if let (Some((_, kept)), Some(whole)) = (kept, whole) {
                *kept = whole;
            }
        }
        Ok(Self {
            year,
            read,
            limits: given,
        })
    }

    /// The year the file is read in.
    #[php(getter)]
    pub fn get_year(&self) -> i64 {
        self.year
    }

    /// Every limit, by name: those given, and the reader's own for the
    /// rest.
    #[php(getter)]
    pub fn get_limits(&self) -> Result<Zval, PhpException> {
        let limits = self
            .limits
            .iter()
            .map(|(name, limit)| ((*name).to_owned(), json!(limit)));
        decoded::php(&Value::Object(limits.collect()))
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
    ) -> Result<Vec<Statement>, PhpException> {
        let bytes: &[u8] = bytes.into();
        let read = match format {
            Some(format) => format.read()?.read(bytes, &options.read),
            None => lunarlight_statement::read(bytes, &options.read).map(|(_, read)| read),
        };
        let read = read.map_err(|error| Unreadable::thrown(&error))?;
        Ok(read
            .into_iter()
            .map(|statement| Statement { statement })
            .collect())
    }
}

/// One statement of a file.
#[php_class]
#[php(name = "Lunarlight\\Statement\\Statement")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Statement {
    /// The statement as the crate read it.
    statement: lunarlight_statement::Statement,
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
    pub fn to_array(&self) -> Result<Zval, PhpException> {
        decoded::php(&written(&self.statement)?)
    }

    /// The statement as JSON, as every language writes it. Unlike
    /// `toArray()`, it tells an empty object from an empty list.
    ///
    /// # Errors
    ///
    /// An `Error` where the statement cannot be written, which the model
    /// always can be.
    pub fn to_json(&self) -> Result<String, PhpException> {
        Ok(written(&self.statement)?.to_string())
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
    pub fn check(&self) -> Result<Zval, PhpException> {
        let verdict = match self.statement.check() {
            Ok(verdict) => written(&verdict)?,
            Err(unbalanced) => json!({ "unbalanced": written(&unbalanced)? }),
        };
        decoded::php(&verdict)
    }
}

/// `value` as the model writes it in every language.
///
/// # Errors
///
/// An `Error` where it cannot be written, which the model's values always
/// can be.
fn written(value: &impl serde::Serialize) -> Result<Value, PhpException> {
    serde_json::to_value(value)
        .ok()
        .ok_or((
            "a statement cannot be written",
            "the model is written as JSON",
        ))
        .map_err(unmet)
}

/// A file that cannot be read, with its `kind`, such as `malformed`. It says
/// where, and never what. Only the extension makes one.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Statement\\Unreadable")]
#[php(extends(ce = unexpected_value_exception, stub = "\\UnexpectedValueException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct Unreadable {
    /// The crate's error, which none is where PHP made the exception with no
    /// constructor, which PHP never does of a final class of an extension.
    error: Option<lunarlight_statement::Error>,
}

#[php_impl]
impl Unreadable {
    /// The name of the refusal in every language, such as `malformed`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.error
            .as_ref()
            .map_or_else(Default::default, lunarlight_statement::Error::kind)
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.get_reason()
    }
}

impl Unreadable {
    /// The `Unreadable` of a file the crate could not read, in its words and
    /// by the id of its message.
    fn thrown(error: &lunarlight_statement::Error) -> PhpException {
        let fields = Self {
            error: Some(error.clone()),
        };
        Made::of(fields, error).thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unreadable {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.error.as_ref(), code)
    }
}

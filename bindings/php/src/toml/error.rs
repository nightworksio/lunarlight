//! `Lunarlight\Toml\TomlError` and its `Reason`: why a file is not read or
//! not changed, and where.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendClassObject;
use lunarlight_toml::Error;

use crate::entries::runtime_exception;
use crate::failure;
use crate::number::{count, whole};
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::steps::{self, Steps};
use crate::thrown::{Made, thrown_by_factories};

/// What is wrong, by the name every language has for it: the bounds of a
/// file, a path the file does not have, and each reason a TOML reader, or a
/// program of a setting, refuses a file for.
#[php_enum]
#[php(name = "Lunarlight\\Toml\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The file is longer than the limits allow.
    #[default]
    #[php(value = "too_large")]
    TooLarge,
    /// The file has more lines than the limits allow.
    #[php(value = "too_many_lines")]
    TooManyLines,
    /// Lists and tables nest deeper than `Toml::MOST_DEPTH`.
    #[php(value = "too_deep")]
    TooDeep,
    /// A key or an item on the path is not there.
    #[php(value = "no_path")]
    NoPath,
    /// The path steps into a value of another kind.
    #[php(value = "mismatch")]
    Mismatch,
    /// The table has the key already.
    #[php(value = "key_exists")]
    KeyExists,
    /// The path names no value of the file a section is taken from.
    #[php(value = "no_source")]
    NoSource,
    /// The path names no section of the file one is taken from: it steps
    /// into a value of another kind there, or names one.
    #[php(value = "source_mismatch")]
    SourceMismatch,
    /// The file is no TOML.
    #[php(value = "toml")]
    Toml,
    /// A program refuses a setting of the file.
    #[php(value = "refused_setting")]
    RefusedSetting,
    /// The file sets a key twice.
    #[php(value = "duplicate_key")]
    DuplicateKey,
    /// A program takes no setting of that name.
    #[php(value = "unknown_field")]
    UnknownField,
    /// A setting a program needs is not there.
    #[php(value = "missing_field")]
    MissingField,
    /// A program's setting is set twice.
    #[php(value = "duplicate_field")]
    DuplicateField,
    /// A setting is of a type the program does not take.
    #[php(value = "invalid_type")]
    InvalidType,
    /// A setting is a value the program does not take.
    #[php(value = "invalid_value")]
    InvalidValue,
    /// A setting holds more or fewer items than the program takes.
    #[php(value = "invalid_length")]
    InvalidLength,
    /// A setting names a case the program does not have.
    #[php(value = "unknown_variant")]
    UnknownVariant,
}

/// Why a file is not read or not changed: what is wrong, and where, as an
/// editor counts.
///
/// It holds nothing of the file but the key path of the setting it is
/// about, which is behind a method: neither its message nor a dump says it,
/// and `withPath()` says both to the file's author.
#[php_class]
#[php(name = "Lunarlight\\Toml\\TomlError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct TomlError {
    reason: Reason,
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl TomlError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// Where it is, in bytes from the start of the file, or nothing where
    /// what was asked is the reason, or a TOML reader named no place.
    #[php(getter)]
    pub fn get_at(&self) -> Option<i64> {
        self.refusal.as_ref()?.at().map(whole)
    }

    /// The line of the file it is on, counted from 1. It is no `$line`,
    /// which an exception holds for the line of PHP it was made on.
    #[php(getter)]
    pub fn get_file_line(&self) -> Option<i64> {
        self.refusal.as_ref()?.line().map(whole)
    }

    /// The column it is in, counted from 1 in characters.
    #[php(getter)]
    pub fn get_column(&self) -> Option<i64> {
        self.refusal.as_ref()?.column().map(whole)
    }

    /// How to put it right, for the file's author, where a refusal of a
    /// TOML reader or of a program says how.
    #[php(getter)]
    pub fn get_fix(&self) -> Option<&'static str> {
        self.refusal.as_ref()?.fix()
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }

    /// The key path of the setting it is about, as the steps `Toml::get()`
    /// reaches it by, an item of an array its index from `0`, where it is
    /// about one.
    pub fn path(&self) -> Option<Vec<String>> {
        steps::path(self.refusal.as_ref()?.path())
    }

    /// The message with the key path of the setting it is about, for the
    /// file's author: `line 3, column 5, setting server.port: …`.
    pub fn with_path(&self) -> String {
        steps::with_path(self.refusal.as_ref(), Error::with_path)
    }

    /// What a TOML reader refused `text` for, as it said it in `message`:
    /// the bytes from `start` to `end` it names, or none where either is
    /// left out, read for its reason, its place and the setting it is at.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `start` or `end` is below zero.
    #[php(sensitive(text, message))]
    pub fn refused(
        text: &str,
        message: &str,
        start: Option<i64>,
        end: Option<i64>,
    ) -> Result<ZBox<ZendClassObject<TomlError>>, PhpException> {
        let start = start
            .map(|start| count::<usize>(start, "a start"))
            .transpose()?;
        let end = end.map(|end| count::<usize>(end, "an end")).transpose()?;
        let span = start.zip(end).map(|(start, end)| start..end);
        Self::made(Error::refused(text, span, message))?.object()
    }

    /// A program's refusal of the setting of `text` at `path`, at the place
    /// it is written: where the file leaves it out, the deepest table or
    /// array on its path the file writes, or the start of the file.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the error.
    #[php(sensitive(text, path))]
    pub fn setting(
        text: &str,
        path: Steps<'_>,
    ) -> Result<ZBox<ZendClassObject<TomlError>>, PhpException> {
        Self::made(Error::setting(text, &path.all()))?.object()
    }
}

impl TomlError {
    /// The crate's refusal, to be thrown.
    pub(super) fn thrown(refusal: Error) -> PhpException {
        Self::made(refusal).map_or_else(std::convert::identity, Made::thrown)
    }

    /// The crate's refusal as an exception. One of a kind PHP has no case
    /// for yet is an `Error` that names it, which no build of the
    /// extension's own crate makes: it is made before it is known to be
    /// needed, as a closure for it would be code no refusal runs.
    fn made(refusal: Error) -> Result<Made<Self>, PhpException> {
        let unknown = failure::uncased(refusal.kind());
        let reason = Reason::try_from(refusal.kind()).or(Err(unknown))?;
        let mut made = Made::of(
            Self {
                reason,
                refusal: None,
            },
            &refusal,
        );
        made.fields.refusal = Some(refusal);
        Ok(made)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for TomlError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}

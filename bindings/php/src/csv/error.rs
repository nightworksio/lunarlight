//! `Lunarlight\Csv\CsvError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_csv::{Error, Kind};

use crate::entries::runtime_exception;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::refused::refused;
use crate::thrown::thrown_by_factories;

/// Why a file was not read, by the name each has in every language. An
/// object PHP makes with no constructor holds the first, which PHP never
/// makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Csv\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The file is larger than is read.
    #[default]
    #[php(value = "too_large")]
    TooLarge,
    /// A byte is not text in an encoding that is read.
    #[php(value = "not_text")]
    NotText,
    /// A quoted cell has no closing quote.
    #[php(value = "unclosed")]
    Unclosed,
    /// The file has more rows than are read.
    #[php(value = "too_many_rows")]
    TooManyRows,
    /// A row is longer than is read.
    #[php(value = "row_too_long")]
    RowTooLong,
    /// A row has more cells than are read.
    #[php(value = "too_many_cells")]
    TooManyCells,
    /// The file has more cells than are read.
    #[php(value = "too_many_file_cells")]
    TooManyFileCells,
    /// A cell is longer than is read.
    #[php(value = "cell_too_long")]
    CellTooLong,
}

/// Why a file was not read: the reason, the byte of the file and its line,
/// and the limit passed. It holds nothing of the file.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Csv\\CsvError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct CsvError {
    reason: Reason,
    refusal: Error,
}

/// A file too large to read, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for CsvError {
    fn default() -> Self {
        Self {
            reason: Reason::default(),
            refusal: Error::new(Kind::TooLarge { most: 0 }, "", 0),
        }
    }
}

#[php_impl]
impl CsvError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The line of the file `$at` is on, counted from 1 at `\n`: for a
    /// row, the line it starts on. It is no `$line`, which an exception
    /// holds for the line of PHP it was made on.
    #[php(getter)]
    pub fn get_file_line(&self) -> i64 {
        whole(self.refusal.line())
    }

    /// The byte of the file it is at, from 0, its byte order mark counted:
    /// where the row refused starts, the first row past the rows read, the
    /// byte that is not text, or the limit of a file too large.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.refusal.at())
    }

    /// The limit passed, in bytes, rows or cells: for each reason but
    /// `Reason::NotText` and `Reason::Unclosed`.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        match self.refusal.reason() {
            Kind::TooLarge { most }
            | Kind::TooManyRows { most }
            | Kind::RowTooLong { most }
            | Kind::TooManyCells { most }
            | Kind::TooManyFileCells { most }
            | Kind::CellTooLong { most } => Some(whole(most)),
            _ => None,
        }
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
}

impl CsvError {
    /// The crate's refusal, to be thrown, as `refused` makes it.
    pub(crate) fn thrown(error: &Error) -> PhpException {
        refused(error, |reason| Self {
            reason,
            refusal: *error,
        })
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it, with its line as the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for CsvError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}

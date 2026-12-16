//! `Lunarlight\Csv\CsvError` and its `Reason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_csv::{Error, Kind};

use crate::entries::runtime_exception;
use crate::failure;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, made_by_factories};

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

/// Why a file was not read: the reason, the line and the byte at fault
/// where there is one, and the limit passed. It holds nothing of the file.
#[php_class]
#[php(name = "Lunarlight\\Csv\\CsvError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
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
            refusal: Error::whole(Kind::TooLarge { most: 0 }),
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

    /// The line of the file the row at fault starts on, or the byte at
    /// fault is on, counted from 1; `null` for a refusal of the whole file.
    /// It is no `$line`, which an exception holds for the line of PHP it
    /// was made on.
    #[php(getter)]
    pub fn get_file_line(&self) -> Option<i64> {
        self.refusal.line().map(whole)
    }

    /// The byte of the file that is not text, its byte order mark counted:
    /// for `Reason::NotText` alone.
    #[php(getter)]
    pub fn get_at(&self) -> Option<i64> {
        self.refusal.at().map(whole)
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
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's
    /// own crate makes: it is made before it is known to be needed, as a
    /// closure for it would be code no refusal runs.
    pub(crate) fn thrown(error: &Error) -> PhpException {
        let unknown = failure::uncased(error.kind());
        let made = Reason::try_from(error.kind()).ok().map(|reason| {
            let fields = Self {
                reason,
                refusal: *error,
            };
            Made::new(fields, error.to_string())
        });
        made.map_or(unknown, Made::thrown)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it, with its line as the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for CsvError {
    fn explain(&self, code: &Code) -> Problem {
        use lunarlight_problem::Explain as _;
        Problem::of(self.refusal.explain(code.held()))
    }
}

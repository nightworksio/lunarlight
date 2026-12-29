//! `Lunarlight\Csv\…`: a file a person uploads or downloads, read within
//! bounds in the encoding and with the delimiter found, and written a row
//! at a time with every cell a spreadsheet would run as a formula guarded,
//! over the crate.
//!
//! A file is taken as its bytes, as the crate takes them, and a text as
//! UTF-8, each piece that is none read as U+FFFD. A refusal holds the kind,
//! the line and the byte at fault and the limit passed, nothing of the
//! file.

mod error;
mod read;
mod write;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::identity::Classes;

pub(crate) use error::{CsvError, Reason};
pub(crate) use read::{Limits, Reading, Row, Table};
pub(crate) use write::Writer;

/// The character every cell of a row is cut at, its value.
#[php_enum]
#[php(name = "Lunarlight\\Csv\\Delimiter")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delimiter {
    /// `,`, what a file is written with unless it says otherwise.
    #[php(value = ",")]
    Comma,
    /// `;`, what a spreadsheet writes where a comma is a decimal point.
    #[php(value = ";")]
    Semicolon,
    /// A tab.
    #[php(value = "\t")]
    Tab,
    /// `|`.
    #[php(value = "|")]
    Pipe,
}

impl Delimiter {
    /// The crate's delimiter this case is.
    pub(crate) const fn read(self) -> lunarlight_csv::Delimiter {
        match self {
            Self::Comma => lunarlight_csv::Delimiter::Comma,
            Self::Semicolon => lunarlight_csv::Delimiter::Semicolon,
            Self::Tab => lunarlight_csv::Delimiter::Tab,
            Self::Pipe => lunarlight_csv::Delimiter::Pipe,
        }
    }

    /// The case the crate's delimiter is, by its character.
    pub(crate) fn of(delimiter: lunarlight_csv::Delimiter) -> Self {
        let mut character = [0; 4];
        let character: &str = delimiter.char().encode_utf8(&mut character);
        Self::try_from(character).unwrap_or(Self::Comma)
    }
}

/// The guard a written cell carries where a spreadsheet would run it as a
/// formula, put on and taken off as the crate does.
#[php_class]
#[php(name = "Lunarlight\\Csv\\Guard")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Guard;

#[php_impl]
impl Guard {
    /// `cell` as it is written: with a `'` before it where it starts with a
    /// sign a spreadsheet runs as a formula, and as it is otherwise.
    #[php(sensitive(cell))]
    pub fn guarded(cell: BinarySlice<u8>) -> String {
        lunarlight_csv::guarded(&String::from_utf8_lossy(cell.into())).into_owned()
    }

    /// `cell` as a reader takes the guard off it where it finds one in a
    /// file.
    #[php(sensitive(cell))]
    pub fn unguarded(cell: BinarySlice<u8>) -> String {
        lunarlight_csv::unguarded(&String::from_utf8_lossy(cell.into())).to_owned()
    }
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Delimiter>()
        .enumeration::<Reason>()
        .identity_class::<CsvError>()
        .identity_class::<Limits>()
        .identity_class::<Row>()
        .identity_class::<Table>()
        .identity_class::<Reading>()
        .identity_class::<Writer>()
        .identity_class::<Guard>()
}

//! `Lunarlight\Csv\Writer`: rows written as a spreadsheet reads them back.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::Delimiter;
use crate::failure;

/// Writes rows one at a time: a cell quoted where it holds the delimiter, a
/// quote or a line end, each with a guard where a spreadsheet would run it
/// as a formula, and each row ending with `\r\n`.
#[php_class]
#[php(name = "Lunarlight\\Csv\\Writer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Writer(lunarlight_csv::Writer);

#[php_impl]
impl Writer {
    /// The byte order mark a file starts with, so a spreadsheet reads it as
    /// UTF-8, which the writer leaves to the caller to write first.
    const MARK: &str = lunarlight_csv::MARK;

    /// A writer that cuts at `,`.
    pub fn __construct() -> Self {
        Self(lunarlight_csv::Writer::new())
    }

    /// The same writer, cutting at `delimiter`.
    pub fn delimiter(&self, delimiter: Delimiter) -> Self {
        Self(self.0.delimiter(delimiter.read()))
    }

    /// `text` as one cell is written.
    #[php(sensitive(text))]
    pub fn cell(&self, text: BinarySlice<u8>) -> String {
        self.0.cell(&String::from_utf8_lossy(text.into()))
    }

    /// `cells` as one row is written, its line end and all.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a cell is no string.
    #[php(sensitive(cells))]
    pub fn row(&self, cells: &ZendHashTable) -> Result<String, PhpException> {
        let cells = cells
            .values()
            .map(|cell| {
                let text = cell.binary_slice::<u8>();
                let text = text.map(|text| String::from_utf8_lossy(text).into_owned());
                text.ok_or_else(|| failure::type_error("a cell is a string"))
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        Ok(self.0.row(&cells))
    }
}

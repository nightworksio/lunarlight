//! `Lunarlight\Csv\Reading`, the `Limits` it reads within, and the `Table`
//! of `Row`s it reads.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{CsvError, Delimiter};
use crate::failure;
use crate::number::{count, limit, whole};

/// What a reading reads at most: the bytes of the file, its rows, the
/// bytes of a row, the cells of a row and of the file, and the bytes of a
/// cell. Past one, the file is refused.
#[php_class]
#[php(name = "Lunarlight\\Csv\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(lunarlight_csv::Limits);

#[php_impl]
impl Limits {
    /// The reading's own limits, which a file a person exported fits.
    pub fn __construct() -> Self {
        Self(lunarlight_csv::Limits::new())
    }

    /// The same limits, reading a file of at most `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, reading at most `rows` rows.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn rows(&self, rows: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.rows(limit(rows)?)))
    }

    /// The same limits, reading a row of at most `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn row_bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.row_bytes(limit(bytes)?)))
    }

    /// The same limits, reading at most `cells` cells in a row.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn cells(&self, cells: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.cells(limit(cells)?)))
    }

    /// The same limits, reading at most `cells` cells in the file.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn file_cells(&self, cells: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.file_cells(limit(cells)?)))
    }

    /// The same limits, reading a cell of at most `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn cell_bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.cell_bytes(limit(bytes)?)))
    }

    /// The most bytes of a file.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The most rows.
    pub fn most_rows(&self) -> i64 {
        whole(self.0.most_rows())
    }

    /// The most bytes of a row.
    pub fn most_row_bytes(&self) -> i64 {
        whole(self.0.most_row_bytes())
    }

    /// The most cells of a row.
    pub fn most_cells(&self) -> i64 {
        whole(self.0.most_cells())
    }

    /// The most cells of the file.
    pub fn most_file_cells(&self) -> i64 {
        whole(self.0.most_file_cells())
    }

    /// The most bytes of a cell.
    pub fn most_cell_bytes(&self) -> i64 {
        whole(self.0.most_cell_bytes())
    }
}

/// How a file is read: within its limits, cut at the delimiter found or at
/// the one it names, and only UTF-8 and UTF-16 after its mark read, unless
/// it reads bytes that are not UTF-8 as Windows-1252.
#[php_class]
#[php(name = "Lunarlight\\Csv\\Reading")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Reading(lunarlight_csv::Reading);

#[php_impl]
impl Reading {
    /// Within the reading's own limits, the delimiter found, and only UTF-8
    /// and UTF-16 after its mark read.
    pub fn __construct() -> Self {
        Self(lunarlight_csv::Reading::new())
    }

    /// The same reading, within `limits`.
    pub fn limits(&self, limits: &Limits) -> Self {
        Self(self.0.limits(limits.0))
    }

    /// The same reading, cutting every row at `delimiter` rather than at
    /// the one found, so a file of one column is not cut at a comma in its
    /// text.
    pub fn delimiter(&self, delimiter: Delimiter) -> Self {
        Self(self.0.delimiter(delimiter.read()))
    }

    /// The same reading, with bytes that are not UTF-8 read as
    /// Windows-1252, as WHATWG's encoding standard reads them.
    pub fn windows1252(&self) -> Self {
        Self(self.0.windows_1252())
    }

    /// The rows of the file `bytes` hold.
    ///
    /// # Errors
    ///
    /// A `CsvError` that says why the file is not read.
    #[php(sensitive(bytes))]
    pub fn read(&self, bytes: BinarySlice<u8>) -> Result<Table, PhpException> {
        self.0
            .read(bytes.into())
            .map(Table)
            .map_err(|error| CsvError::thrown(&error))
    }

    /// The text the file `bytes` hold is read as, before it is cut into
    /// rows, its byte order mark left out.
    ///
    /// # Errors
    ///
    /// A `CsvError` that says why the file is not read as text.
    #[php(sensitive(bytes))]
    pub fn decode(&self, bytes: BinarySlice<u8>) -> Result<String, PhpException> {
        let decoded = self.0.decode(bytes.into());
        decoded
            .map(std::borrow::Cow::into_owned)
            .map_err(|error| CsvError::thrown(&error))
    }

    /// The rows of `text`, a file already read as text.
    ///
    /// # Errors
    ///
    /// A `CsvError` that says why the text is not read.
    #[php(sensitive(text))]
    pub fn text(&self, text: BinarySlice<u8>) -> Result<Table, PhpException> {
        let text = String::from_utf8_lossy(text.into());
        self.0
            .text(&text)
            .map(Table)
            .map_err(|error| CsvError::thrown(&error))
    }
}

/// The rows of a file, with the delimiter they were cut at and the
/// encoding they were read in. Its cells are behind `rows()`, as a file
/// may hold what its owner keeps to themselves. Only the extension makes
/// one.
#[php_class]
#[php(name = "Lunarlight\\Csv\\Table")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Table(lunarlight_csv::Table);

#[php_impl]
impl Table {
    /// The delimiter its rows were cut at.
    ///
    /// # Errors
    ///
    /// An `Error` where the crate cuts at one PHP has no case for yet, which
    /// no build of the extension's own crate does.
    #[php(getter)]
    pub fn get_delimiter(&self) -> Result<Delimiter, PhpException> {
        let delimiter = self.0.delimiter();
        let case = Delimiter::of(delimiter);
        case.ok_or(delimiter.char()).map_err(failure::uncased)
    }

    /// The encoding it was read in, as WHATWG names it: `utf-8`,
    /// `utf-16le`, `utf-16be` or `windows-1252`.
    #[php(getter)]
    pub fn get_encoding(&self) -> &'static str {
        self.0.encoding().name()
    }

    /// Whether a byte order mark was left out.
    #[php(getter)]
    pub fn get_marked(&self) -> bool {
        self.0.marked()
    }

    /// Its rows, in the order of the file.
    pub fn rows(&self) -> Vec<Row> {
        self.0.rows().iter().cloned().map(Row).collect()
    }
}

/// One row of a file, with the line it starts on. Its cells are behind
/// `cells()`. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Csv\\Row")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Row(lunarlight_csv::Row);

#[php_impl]
impl Row {
    /// The line of the file it starts on, counted from 1.
    #[php(getter)]
    pub fn get_line(&self) -> i64 {
        whole(self.0.line())
    }

    /// Its cells, in order.
    pub fn cells(&self) -> Vec<String> {
        self.0.cells().to_vec()
    }

    /// The cell at `index`, from 0, or the empty text where the row is
    /// shorter: a row an export ends early has its cells left out.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `index` is below 0.
    pub fn cell(&self, index: i64) -> Result<String, PhpException> {
        let index = count(index, "an index of a cell")?;
        Ok(self.0.cell(index).to_owned())
    }

    /// Whether no cell holds anything but whitespace.
    pub fn is_blank(&self) -> bool {
        self.0.is_blank()
    }
}

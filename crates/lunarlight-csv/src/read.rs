//! Cutting a file into rows of cells.

use std::borrow::Cow;
use std::fmt;

use lunarlight_lines::{Decoded, Decoding, Encoding, Ends};

use crate::error::{Error, Kind};
use crate::limits::Limits;
use crate::write::Delimiter;

/// The delimiters a reading finds, in the order it prefers them: the comma
/// of RFC 4180, the semicolon of a spreadsheet whose decimal sign is the
/// comma, the tab of "Unicode text", and the pipe some exports use.
pub const DELIMITERS: [char; 4] = [',', ';', '\t', '|'];

/// The byte order mark, as text: a reader of text already read leaves it
/// out as a reader of bytes does.
const MARK: char = '\u{FEFF}';

/// How a file is read: its limits, its delimiter, and whether bytes that
/// are not UTF-8 are read as Windows-1252.
///
/// ```
/// use lunarlight_csv::{Delimiter, Limits, Reading};
///
/// let reading = Reading::new().delimiter(Delimiter::Semicolon).limits(Limits::new().rows(10));
/// let table = reading.read(b"a;b\n\"c;d\";e\n").unwrap();
/// assert_eq!(table.rows()[1].cells(), ["c;d", "e"]);
/// assert_eq!(table.rows()[1].line(), 2);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reading {
    limits: Limits,
    delimiter: Option<Delimiter>,
    windows_1252: bool,
}

impl Reading {
    /// Within [`Limits::new`], the delimiter found, and only UTF-8 and
    /// UTF-16 after its mark read.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            limits: Limits::new(),
            delimiter: None,
            windows_1252: false,
        }
    }

    /// The same reading, within `limits`.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The same reading, cutting every row at `delimiter` rather than at
    /// the one found. A format that names its delimiter is read by it, so
    /// that a file of one column is not cut at a comma in its text. It is
    /// one of the four a reading finds: a quote or a line end cuts nothing
    /// a reader can tell from a cell.
    #[must_use]
    pub const fn delimiter(mut self, delimiter: Delimiter) -> Self {
        self.delimiter = Some(delimiter);
        self
    }

    /// The same reading, with bytes that are not UTF-8 read as
    /// Windows-1252, as WHATWG's encoding standard reads it: every byte is a
    /// character there, so an old export's names stay names. Off unless
    /// set, since text read so is text no reader can tell from what was
    /// meant.
    #[must_use]
    pub const fn windows_1252(mut self) -> Self {
        self.windows_1252 = true;
        self
    }

    /// The rows of the file `bytes` hold.
    ///
    /// # Errors
    ///
    /// What [`decode`](Self::decode) refuses, and what
    /// [`text`](Self::text) refuses.
    pub fn read(&self, bytes: &[u8]) -> Result<Table, Error> {
        let decoded = self.decoded(bytes)?;
        let (rows, delimiter) = self.cut(decoded.text())?;
        Ok(Table {
            rows,
            delimiter,
            encoding: decoded.encoding(),
            marked: decoded.marked(),
        })
    }

    /// The text the file `bytes` hold is read as, before it is cut into
    /// rows, its byte order mark left out: for a reader that looks at the
    /// text itself, as one that tells a file's format by how it starts.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] for more bytes than are read, counted before they
    /// are decoded, and [`Kind::NotText`] with its byte and line for bytes
    /// that are not text.
    pub fn decode<'b>(&self, bytes: &'b [u8]) -> Result<Cow<'b, str>, Error> {
        self.decoded(bytes).map(Decoded::into_text)
    }

    /// The bytes read as text, with how they were read.
    fn decoded<'b>(&self, bytes: &'b [u8]) -> Result<Decoded<'b>, Error> {
        let most = self.limits.most_bytes();
        let decoding = Decoding::new(most).utf16().ends(Ends::Newline);
        let decoding = if self.windows_1252 {
            decoding.windows_1252()
        } else {
            decoding
        };
        decoding
            .decode(bytes)
            .map_err(|error| Error::decoded(error, most))
    }

    /// The rows of `text`, read already, its byte order mark left out as
    /// [`read`](Self::read) leaves it out of bytes.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] for a text of more bytes than are read,
    /// [`Kind::Unclosed`] for a quoted cell that never closes, on the line
    /// its row starts on, and the kind of each other limit the text passes,
    /// on the line of the row that passes it where it is about a row.
    pub fn text(&self, text: &str) -> Result<Table, Error> {
        let most = self.limits.most_bytes();
        if text.len() > most {
            return Err(Error::whole(Kind::TooLarge { most }));
        }
        let unmarked = text.strip_prefix(MARK);
        let (rows, delimiter) = self.cut(unmarked.unwrap_or(text))?;
        Ok(Table {
            rows,
            delimiter,
            encoding: Encoding::Utf8,
            marked: unmarked.is_some(),
        })
    }

    /// The rows of `text`, and the delimiter they were cut at.
    fn cut(&self, text: &str) -> Result<(Vec<Row>, Delimiter), Error> {
        let delimiter = self.delimiter.unwrap_or_else(|| self.found(text));
        Ok((cut(text, delimiter.char(), self.limits, false)?, delimiter))
    }

    /// The delimiter under which the first row of `text` has the most
    /// cells, as [`DELIMITERS`] orders them where two cut it alike, and the
    /// comma where none cuts it.
    ///
    /// The first row is cut as every row is, within the limit of a row and
    /// no other, and a first row that is refused under a delimiter is no
    /// row under it.
    fn found(&self, text: &str) -> Delimiter {
        let first = Limits::new()
            .rows(usize::MAX)
            .row_bytes(self.limits.most_row_bytes())
            .cells(usize::MAX)
            .file_cells(usize::MAX)
            .cell_bytes(usize::MAX);
        let cells = |delimiter: Delimiter| {
            cut(text, delimiter.char(), first, true)
                .ok()
                .and_then(|rows| rows.first().map(|row| row.cells.len()))
                .unwrap_or_default()
        };
        let mut best = (Delimiter::Comma, 1);
        for delimiter in Delimiter::ALL {
            let count = cells(delimiter);
            if count > best.1 {
                best = (delimiter, count);
            }
        }
        best.0
    }
}

/// [`Reading::new`].
impl Default for Reading {
    fn default() -> Self {
        Self::new()
    }
}

/// Every row of `text`, cut at `delimiter` within `limits`, or the first
/// alone where `first` says so.
///
/// A `\r` outside quotes that a `\n` follows is the row's line end, so it
/// is no character of the cell and counts toward neither bound; until the
/// `\n` comes it is held aside, and a `\r` that no `\n` follows is a
/// character of its cell after all. A `\r` inside quotes is always one.
fn cut(text: &str, delimiter: char, limits: Limits, first: bool) -> Result<Vec<Row>, Error> {
    let mut rows = Vec::new();
    let mut row = Row::starting(1);
    let mut cell = String::new();
    // Whether the reader is inside quotes, whether this cell opened with
    // one, and whether the cell ends in a `\r` outside quotes, which a
    // `\n` would make the row's line end.
    let (mut quoted, mut opened, mut ending) = (false, false, false);
    let (mut line, mut length) = (1usize, 0usize);
    // The cells of the rows read before this one, which the file is held to
    // with this one's.
    let mut done = 0usize;
    let mut characters = text.chars().peekable();
    while let Some(found) = characters.next() {
        // Both count what the text holds, which is less than `usize::MAX`.
        length = length.saturating_add(found.len_utf8());
        if found == '\n' {
            line = line.saturating_add(1);
        }
        if quoted {
            match found {
                '"' if characters.next_if_eq(&'"').is_some() => cell.push('"'),
                '"' => quoted = false,
                _ => cell.push(found),
            }
            ending = false;
        } else if found == '"' && cell.is_empty() && !opened {
            (quoted, opened) = (true, true);
        } else if found == delimiter || found == '\n' {
            if found == '\n' && ending {
                cell.pop();
            }
            row.cells.push(std::mem::take(&mut cell));
            (opened, ending) = (false, false);
            if found == '\n' {
                // The line end counts toward no row: the row it ends is held
                // to its cells, and the next starts with none of its bytes.
                length = 0;
                held(&rows, &row, length, "", limits, false, done)?;
                // No more cells than the text's bytes, which a `usize` holds.
                done = done.saturating_add(row.cells.len());
                rows.push(std::mem::replace(&mut row, Row::starting(line)));
                if first {
                    return Ok(rows);
                }
            }
        } else {
            cell.push(found);
            ending = found == '\r';
        }
        held(&rows, &row, length, &cell, limits, ending, done)?;
    }
    if quoted {
        return Err(Error::on(Kind::Unclosed, row.line));
    }
    // A `\r` that ends the text is a character of its cell.
    held(&rows, &row, length, &cell, limits, false, done)?;
    if !cell.is_empty() || !row.cells.is_empty() || opened {
        row.cells.push(cell);
        held(&rows, &row, length, "", limits, false, done)?;
        rows.push(row);
    }
    if rows.len() > limits.most_rows() {
        return Err(Error::whole(Kind::TooManyRows {
            most: limits.most_rows(),
        }));
    }
    Ok(rows)
}

/// Refuses what is read so far where it passes a limit: the rows, the
/// bytes of the row, `length`, and of the cell, the cells of the row, and
/// the cells of the file, `done` of the rows before it and the row's own,
/// in that order. A `\r` held aside, where `ending` says so, is not
/// counted.
fn held(
    rows: &[Row],
    row: &Row,
    length: usize,
    cell: &str,
    limits: Limits,
    ending: bool,
    done: usize,
) -> Result<(), Error> {
    let aside = usize::from(ending);
    if rows.len() > limits.most_rows() {
        return Err(Error::whole(Kind::TooManyRows {
            most: limits.most_rows(),
        }));
    }
    if length.saturating_sub(aside) > limits.most_row_bytes() {
        let most = limits.most_row_bytes();
        return Err(Error::on(Kind::RowTooLong { most }, row.line));
    }
    if cell.len().saturating_sub(aside) > limits.most_cell_bytes() {
        let most = limits.most_cell_bytes();
        return Err(Error::on(Kind::CellTooLong { most }, row.line));
    }
    if row.cells.len() > limits.most_cells() {
        let most = limits.most_cells();
        return Err(Error::on(Kind::TooManyCells { most }, row.line));
    }
    if done.saturating_add(row.cells.len()) > limits.most_file_cells() {
        let most = limits.most_file_cells();
        return Err(Error::whole(Kind::TooManyFileCells { most }));
    }
    Ok(())
}

/// The rows of a file, with the delimiter they were cut at and the
/// encoding they were read in.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Table {
    rows: Vec<Row>,
    delimiter: Delimiter,
    encoding: Encoding,
    marked: bool,
}

impl Table {
    /// Its rows, in the order of the file.
    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Its rows, to keep.
    #[must_use]
    pub fn into_rows(self) -> Vec<Row> {
        self.rows
    }

    /// The delimiter its rows were cut at: the one named, or the one found.
    #[must_use]
    pub const fn delimiter(&self) -> Delimiter {
        self.delimiter
    }

    /// The encoding the file was read in.
    #[must_use]
    pub const fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Whether the file opened with a byte order mark, which no cell holds.
    /// A writer that puts the file back writes one again.
    #[must_use]
    pub const fn marked(&self) -> bool {
        self.marked
    }
}

/// Says how many rows there are and how they were read, and never what a
/// cell holds.
impl fmt::Debug for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Table")
            .field("rows", &self.rows.len())
            .field("delimiter", &self.delimiter)
            .field("encoding", &self.encoding)
            .field("marked", &self.marked)
            .finish()
    }
}

/// One row of a file: the line it starts on, and its cells.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Row {
    line: usize,
    cells: Vec<String>,
}

impl Row {
    const fn starting(line: usize) -> Self {
        Self {
            line,
            cells: Vec::new(),
        }
    }

    /// The line it starts on, counted from one at `\n`. A quoted cell may
    /// hold line ends, so a row may start lines after the one before it.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Its cells, without their quotes.
    #[must_use]
    pub fn cells(&self) -> &[String] {
        &self.cells
    }

    /// Its cells, to keep.
    #[must_use]
    pub fn into_cells(self) -> Vec<String> {
        self.cells
    }

    /// The cell at `index`, from 0, or the empty text where the row is
    /// shorter: a row an export ends early has its cells left out.
    #[must_use]
    pub fn cell(&self, index: usize) -> &str {
        self.cells.get(index).map_or("", String::as_str)
    }

    /// Whether no cell holds anything but whitespace, as the empty line at
    /// the end of an export does not.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.cells.iter().all(|cell| cell.trim().is_empty())
    }
}

/// Says which line the row starts on and how many cells it has, and never
/// what they hold.
impl fmt::Debug for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Row")
            .field("line", &self.line)
            .field("cells", &self.cells.len())
            .finish()
    }
}

#[cfg(test)]
mod tests;

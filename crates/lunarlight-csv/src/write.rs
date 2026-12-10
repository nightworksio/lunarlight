//! Writing rows a spreadsheet opens as text.

use crate::guard::guarded;
use crate::read::DELIMITERS;

/// The byte order mark, written first, that makes Excel read a file as
/// UTF-8: without it, Excel reads one as the encoding of the computer's
/// locale.
pub const MARK: &str = "\u{FEFF}";

/// The delimiter a writer cuts cells with: one that every spreadsheet reads
/// and a [`Reading`](crate::Reading) finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Delimiter {
    /// `,`, RFC 4180's.
    #[default]
    Comma,
    /// `;`, which a spreadsheet whose decimal sign is the comma reads.
    Semicolon,
    /// A tab.
    Tab,
    /// `|`.
    Pipe,
}

impl Delimiter {
    /// Every delimiter, in the order a reading prefers them where two cut a
    /// first row alike.
    pub const ALL: [Self; 4] = [Self::Comma, Self::Semicolon, Self::Tab, Self::Pipe];

    /// The character it is.
    #[must_use]
    pub const fn char(self) -> char {
        match self {
            Self::Comma => ',',
            Self::Semicolon => ';',
            Self::Tab => '\t',
            Self::Pipe => '|',
        }
    }
}

/// Writes rows of cells as CSV that a spreadsheet opens as text.
///
/// Each cell is [`guarded`] where a spreadsheet would run it as a formula,
/// and quoted where it holds a quote, a line end or any delimiter a reader
/// may cut at, or starts with a byte order mark, its quotes doubled, so
/// that it reads back whole whichever delimiter the reader finds. A row
/// ends with `\r\n`.
///
/// ```
/// use lunarlight_csv::{Delimiter, Reading, Writer, unguarded};
///
/// let writer = Writer::new().delimiter(Delimiter::Semicolon);
/// let file = [["name", "note"], ["=cmd", "say \"hi\"\nthen go"]]
///     .map(|row| writer.row(row))
///     .concat();
/// assert_eq!(file, "name;note\r\n'=cmd;\"say \"\"hi\"\"\nthen go\"\r\n");
///
/// let table = Reading::new().read(file.as_bytes()).unwrap();
/// let back: Vec<&str> = table.rows()[1].cells().iter().map(|cell| unguarded(cell)).collect();
/// assert_eq!(back, ["=cmd", "say \"hi\"\nthen go"]);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Writer {
    delimiter: Delimiter,
}

impl Writer {
    /// A writer that cuts cells with a comma.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            delimiter: Delimiter::Comma,
        }
    }

    /// The same writer, cutting cells with `delimiter`.
    #[must_use]
    pub const fn delimiter(mut self, delimiter: Delimiter) -> Self {
        self.delimiter = delimiter;
        self
    }

    /// `text` as one cell: guarded, and quoted where it must be.
    ///
    /// A cell that starts with a byte order mark is quoted too: as the
    /// first cell of a file it would be read as the file's own mark and
    /// left out, and in quotes it is a character of its cell.
    #[must_use]
    pub fn cell(&self, text: &str) -> String {
        let safe = guarded(text);
        let quoted = safe.starts_with(MARK)
            || safe.chars().any(|character| {
                matches!(character, '"' | '\r' | '\n') || DELIMITERS.contains(&character)
            });
        if !quoted {
            return safe.into_owned();
        }
        let mut written = String::with_capacity(safe.len().saturating_add(2));
        written.push('"');
        written.push_str(&safe.replace('"', "\"\""));
        written.push('"');
        written
    }

    /// `cells` as one row, each written as [`cell`](Self::cell) writes it,
    /// ended with `\r\n`. A row of no cells is an empty line, which a
    /// reader reads as a row of one empty cell.
    #[must_use]
    pub fn row<C: AsRef<str>>(&self, cells: impl IntoIterator<Item = C>) -> String {
        let mut written = String::new();
        for (index, cell) in cells.into_iter().enumerate() {
            if index > 0 {
                written.push(self.delimiter.char());
            }
            written.push_str(&self.cell(cell.as_ref()));
        }
        written.push_str("\r\n");
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Reading, unguarded};

    #[test]
    fn a_plain_cell_is_written_as_it_is() {
        let writer = Writer::new();
        assert_eq!(writer.cell("Café Plein"), "Café Plein");
        assert_eq!(writer.cell(""), "");
        assert_eq!(writer.cell("5\" pipe"), "\"5\"\" pipe\"");
    }

    #[test]
    fn a_cell_with_a_quote_a_line_end_or_any_delimiter_is_quoted() {
        let writer = Writer::new();
        for (cell, written) in [
            ("a,b", "\"a,b\""),
            ("a;b", "\"a;b\""),
            ("a\tb", "\"a\tb\""),
            ("a|b", "\"a|b\""),
            ("a\nb", "\"a\nb\""),
            ("a\rb", "\"a\rb\""),
            ("say \"hi\"", "\"say \"\"hi\"\"\""),
        ] {
            assert_eq!(writer.cell(cell), written, "{cell:?}");
        }
    }

    #[test]
    fn a_formula_is_guarded_before_it_is_quoted() {
        let writer = Writer::new();
        assert_eq!(writer.cell("=1+1"), "'=1+1");
        assert_eq!(writer.cell("\t=1"), "\"'\t=1\"");
        assert_eq!(writer.cell("=\"x\""), "\"'=\"\"x\"\"\"");
    }

    #[test]
    fn a_row_is_its_cells_cut_by_the_delimiter_and_ended_with_crlf() {
        assert_eq!(Writer::new().row(["a", "b,c", ""]), "a,\"b,c\",\r\n");
        assert_eq!(Writer::default().row(Vec::<String>::new()), "\r\n");
        for (delimiter, written) in [
            (Delimiter::Comma, "a,b\r\n"),
            (Delimiter::Semicolon, "a;b\r\n"),
            (Delimiter::Tab, "a\tb\r\n"),
            (Delimiter::Pipe, "a|b\r\n"),
        ] {
            assert_eq!(Writer::new().delimiter(delimiter).row(["a", "b"]), written);
            assert!(DELIMITERS.contains(&delimiter.char()));
        }
        assert_eq!(Delimiter::ALL.map(Delimiter::char), DELIMITERS);
        assert_eq!(Delimiter::default(), Delimiter::Comma);
    }

    #[test]
    fn a_cell_that_starts_with_a_mark_is_quoted_so_no_reader_takes_it_for_the_file_s() {
        let writer = Writer::new();
        assert_eq!(writer.cell("\u{FEFF}a"), "\"\u{FEFF}a\"");
        assert_eq!(writer.cell("a\u{FEFF}"), "a\u{FEFF}");
        // The bytes a fuzzer found: UTF-16 whose first character after its
        // mark is a second mark, which is text.
        let bytes = b"\xFE\xFF\xFE\xFF\xD1\xD5\xEF\xBB\xBF\xBB";
        let table = Reading::new()
            .delimiter(Delimiter::Tab)
            .read(bytes)
            .unwrap();
        let first = table.rows()[0].cells();
        assert_eq!(first, ["\u{FEFF}\u{D1D5}\u{EFBB}\u{BFBB}"]);
        let written = writer.row(first);
        let again = Reading::new()
            .delimiter(Delimiter::Comma)
            .text(&written)
            .unwrap();
        assert!(!again.marked());
        assert_eq!(again.rows()[0].cells(), first);
    }

    #[test]
    fn what_is_written_reads_back_as_it_was_whichever_delimiter() {
        let cells = ["=1", "a,b;c\t|d", "\"", "\r\n", "'tis", "-5", " @x", ""];
        for delimiter in [
            Delimiter::Comma,
            Delimiter::Semicolon,
            Delimiter::Tab,
            Delimiter::Pipe,
        ] {
            let writer = Writer::new().delimiter(delimiter);
            let file = format!(
                "{MARK}{}{}",
                writer.row(["h1", "h2", "h3", "h4", "h5", "h6", "h7", "h8"]),
                writer.row(cells)
            );
            let table = Reading::new().text(&file).unwrap();
            assert_eq!(table.delimiter(), delimiter);
            assert!(table.marked());
            let back: Vec<&str> = table.rows()[1]
                .cells()
                .iter()
                .map(|cell| unguarded(cell))
                .collect();
            assert_eq!(back, cells, "{delimiter:?}");
        }
    }
}

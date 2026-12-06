//! Cutting a delimited file into rows of cells.
//!
//! A cell may be wrapped in double quotes, and then holds the delimiter, a
//! line break or a doubled quote as text. A quote opens a cell only at its
//! very start: one further in is an inch mark or a typing error, and is
//! kept as written.

use crate::ceiling::Ceilings;
use crate::error::Error;

/// One row of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    /// The line the row starts on.
    pub line: usize,
    /// Its cells, without their quotes.
    pub cells: Vec<String>,
}

impl Row {
    /// Whether no cell of the row holds anything, as the empty line at the
    /// end of an export does not.
    pub(crate) fn blank(&self) -> bool {
        self.cells.iter().all(|cell| cell.trim().is_empty())
    }

    /// The cell at `index`, or nothing where the row has no such cell.
    pub(crate) fn cell(&self, index: usize) -> &str {
        self.cells.get(index).map_or("", String::as_str)
    }
}

/// Every row of `text`, in the order of the file.
///
/// The ceilings on the length of a row, the number of rows and the length
/// of a cell are held here, so a file of one endless row is refused before
/// anything is built from it.
///
/// # Errors
///
/// The error of the ceiling the file passes, and [`Error::Malformed`] for
/// a quoted cell that never closes.
pub(crate) fn rows(text: &str, delimiter: char, ceilings: &Ceilings) -> Result<Vec<Row>, Error> {
    let mut rows = Vec::new();
    let mut row = Row {
        line: 1,
        cells: Vec::new(),
    };
    let mut cell = String::new();
    // Whether the reader is inside quotes, and whether this cell opened
    // with one.
    let (mut quoted, mut opened) = (false, false);
    let (mut line, mut length) = (1usize, 0usize);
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
        } else if found == '"' && cell.is_empty() && !opened {
            (quoted, opened) = (true, true);
        } else if found == delimiter || found == '\n' {
            if found == '\n' && cell.ends_with('\r') {
                cell.pop();
            }
            row.cells.push(std::mem::take(&mut cell));
            opened = false;
            if found == '\n' {
                rows.push(std::mem::replace(
                    &mut row,
                    Row {
                        line,
                        cells: Vec::new(),
                    },
                ));
                length = 0;
            }
        } else {
            cell.push(found);
        }
        if rows.len() > ceilings.lines {
            return Err(Error::TooManyLines {
                limit: ceilings.lines,
            });
        }
        if length > ceilings.line {
            return Err(Error::LineTooLong {
                line: row.line,
                limit: ceilings.line,
            });
        }
        if cell.len() > ceilings.field {
            return Err(Error::FieldTooLong {
                line: row.line,
                limit: ceilings.field,
            });
        }
    }
    if quoted {
        return Err(Error::Malformed { line: row.line });
    }
    if !cell.is_empty() || !row.cells.is_empty() || opened {
        row.cells.push(cell);
        rows.push(row);
    }
    if rows.len() > ceilings.lines {
        return Err(Error::TooManyLines {
            limit: ceilings.lines,
        });
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(text: &str) -> Vec<Vec<String>> {
        let rows = rows(text, ',', &Ceilings::default()).unwrap();
        rows.into_iter().map(|row| row.cells).collect()
    }

    fn refusal(text: &str, ceilings: Ceilings) -> Error {
        rows(text, ',', &ceilings).unwrap_err()
    }

    #[test]
    fn a_file_is_rows_of_cells_numbered_by_the_line_they_start_on() {
        let read = rows("a,b\n\nc,\"d\ne\"\nf", ',', &Ceilings::default()).unwrap();
        let lines: Vec<usize> = read.iter().map(|row| row.line).collect();
        assert_eq!(lines, [1, 2, 3, 5]);
        assert_eq!(
            cells("a,b\n\nc,\"d\ne\"\nf"),
            [vec!["a", "b"], vec![""], vec!["c", "d\ne"], vec!["f"]]
        );
    }

    #[test]
    fn the_last_row_needs_no_line_break_and_a_final_break_adds_no_row() {
        assert_eq!(cells("a,b"), [["a", "b"]]);
        assert_eq!(cells("a,b\n"), [["a", "b"]]);
        assert_eq!(cells("a,b\r\nc,d\r\n"), [["a", "b"], ["c", "d"]]);
        assert_eq!(cells("a,"), [["a", ""]]);
        assert_eq!(cells(","), [["", ""]]);
        assert_eq!(cells("\"\""), [[""]]);
        assert_eq!(cells(""), Vec::<Vec<String>>::new());
    }

    #[test]
    fn a_quoted_cell_holds_delimiters_line_breaks_and_doubled_quotes() {
        assert_eq!(
            cells("\"a,b\",\"say \"\"hi\"\"\",\"\",\"x\r\ny\""),
            [["a,b", "say \"hi\"", "", "x\r\ny"]]
        );
        assert_eq!(cells("\"a\"\r\n\"b\""), [["a"], ["b"]]);
    }

    #[test]
    fn a_quote_inside_a_cell_is_text() {
        assert_eq!(cells("5\" pijp,a\"b\"c"), [["5\" pijp", "a\"b\"c"]]);
        assert_eq!(cells("\"a\"b,c"), [["ab", "c"]]);
        assert_eq!(cells("\"a\"\"\"b\""), [["a\"b\""]]);
    }

    #[test]
    fn another_delimiter_cuts_the_same_way() {
        let read = rows("a;b,c;\"d;e\"", ';', &Ceilings::default()).unwrap();
        assert_eq!(read[0].cells, ["a", "b,c", "d;e"]);
    }

    #[test]
    fn a_row_says_whether_it_holds_anything_and_gives_no_cell_past_its_end() {
        let read = rows(" , \nx,y", ',', &Ceilings::default()).unwrap();
        assert!(read[0].blank());
        assert!(!read[1].blank());
        assert_eq!(
            (read[1].cell(0), read[1].cell(1), read[1].cell(2)),
            ("x", "y", "")
        );
    }

    #[test]
    fn a_quote_that_never_closes_is_malformed_on_the_line_its_row_starts() {
        assert_eq!(
            refusal("a\nb,\"c\nd\n", Ceilings::default()),
            Error::Malformed { line: 2 }
        );
    }

    #[test]
    fn the_ceilings_are_held() {
        let lines = Ceilings {
            lines: 2,
            ..Ceilings::default()
        };
        assert_eq!(rows("a\nb\n", ',', &lines).map(|rows| rows.len()), Ok(2));
        assert_eq!(rows("a\nb", ',', &lines).map(|rows| rows.len()), Ok(2));
        assert_eq!(
            refusal("a\nb\nc\n", lines),
            Error::TooManyLines { limit: 2 }
        );
        assert_eq!(refusal("a\nb\nc", lines), Error::TooManyLines { limit: 2 });
        let line = Ceilings {
            line: 4,
            ..Ceilings::default()
        };
        assert_eq!(rows("abc\nab,c", ',', &line).map(|rows| rows.len()), Ok(2));
        assert_eq!(
            refusal("abc\nab,cd", line),
            Error::LineTooLong { line: 2, limit: 4 }
        );
        assert_eq!(
            refusal("abc\n\"b\nc\"", line),
            Error::LineTooLong { line: 2, limit: 4 }
        );
        let field = Ceilings {
            field: 2,
            ..Ceilings::default()
        };
        assert_eq!(rows("ab,cd", ',', &field).map(|rows| rows.len()), Ok(1));
        assert_eq!(
            refusal("ab\nab,cde", field),
            Error::FieldTooLong { line: 2, limit: 2 }
        );
    }
}

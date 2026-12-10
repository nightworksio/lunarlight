//! Reading the CSV a bank lets a customer download.
//!
//! No two banks agree on a CSV, and one bank's changes with its website.
//! So a file is read by a profile, which says where each fact stands: a
//! [`Named`] profile finds its columns by the header, and a [`Positional`]
//! one by their place in a file that has no header to go by. The profiles
//! of four banks are built in, and a caller writes its own for another.
//!
//! A CSV states no balances, so a statement read from one cannot be
//! checked against itself. A file that holds several of the customer's
//! accounts becomes one statement per account, in the order they first
//! appear.
//!
//! A file is read as `lunarlight-csv` reads it: UTF-16 in the byte order
//! its mark says, as a spreadsheet saves "Unicode text", UTF-8, or else
//! Windows-1252.
//!
//! # What an entry's `raw` holds
//!
//! Under a named profile, every cell that holds anything, by its header
//! as the file writes it. Under a positional one, the same by its place:
//! `column_00` is the first cell of a row.

mod named;
mod positional;
mod profiles;

use lunarlight_csv::{Kind, Reading};

/// What separates the cells of a profile's export: one a spreadsheet writes
/// and `lunarlight-csv` reads.
pub use lunarlight_csv::Delimiter;
pub(crate) use lunarlight_csv::Row;

use crate::error::Error;
use crate::limit::Limits;
use crate::model::{Account, Entry, Remark, Statement};

pub use named::{Amounts, Denomination, Named};
pub use positional::Positional;

/// Every row of `text`, its cells cut at `delimiter`, as `lunarlight-csv`
/// cuts them, held to the limits of a line, the lines and a field.
///
/// The file was held to its bytes before it was decoded, so the text is not
/// held to them again: Windows-1252 decodes into more bytes than it was.
///
/// # Errors
///
/// The error of the limit the text passes, and [`Error::Malformed`] for a
/// quoted cell that never closes, each on the line its row starts.
pub(crate) fn rows(text: &str, delimiter: Delimiter, limits: &Limits) -> Result<Vec<Row>, Error> {
    let held = lunarlight_csv::Limits::new()
        .bytes(usize::MAX)
        .rows(limits.most_lines())
        .row_bytes(limits.most_line())
        .cells(limits.most_cells())
        .file_cells(limits.most_file_cells())
        .cell_bytes(limits.most_field());
    let reading = Reading::new().delimiter(delimiter).limits(held);
    Ok(reading.text(text).map_err(refused)?.into_rows())
}

/// `error` as the kind of this crate it is: a line, the lines and a field
/// are what `csv` calls a row, the rows and a cell.
fn refused(error: lunarlight_csv::Error) -> Error {
    let line = error.line().unwrap_or_default();
    match error.reason() {
        Kind::Unclosed => Error::Malformed { line },
        Kind::RowTooLong { most } => Error::LineTooLong { line, limit: most },
        Kind::TooManyRows { most } => Error::TooManyLines { limit: most },
        Kind::CellTooLong { most } => Error::FieldTooLong { line, limit: most },
        Kind::TooManyCells { most } => Error::TooManyCells { line, limit: most },
        Kind::TooManyFileCells { most } => Error::TooManyFileCells { limit: most },
        Kind::TooLarge { most } => Error::TooLarge { limit: most },
        _ => Error::NotText,
    }
}

/// The statements a file's rows are filed into, one per account of the
/// customer's.
#[derive(Default)]
struct Filed {
    /// Each statement, and how many of its rows were not booked.
    statements: Vec<(Statement, usize)>,
}

impl Filed {
    /// Files a row of the account `own`: its entry, or `None` for a row
    /// the bank has not booked.
    fn file(&mut self, own: Option<&str>, entry: Option<Entry>) {
        let is = |statement: &Statement| {
            statement.account.as_ref().map(|own| own.number.as_str()) == own
        };
        if !self.statements.iter().any(|(statement, _)| is(statement)) {
            let account = own.map(|number| Account {
                number: number.to_owned(),
                currency: None,
            });
            self.statements.push((
                Statement {
                    account,
                    ..Statement::default()
                },
                0,
            ));
        }
        // The account's statement is there by now, and it is the only one.
        let skipped = usize::from(entry.is_none());
        let mut entry = entry;
        let found = self
            .statements
            .iter_mut()
            .filter(|(statement, _)| is(statement));
        for (statement, not_booked) in found {
            statement.entries.extend(entry.take());
            // One for each entry left out, fewer than the file's rows.
            *not_booked = not_booked.saturating_add(skipped);
        }
    }

    /// The statements, each with a remark on what was left out of it.
    fn finish(self) -> Vec<Statement> {
        let finished = self.statements.into_iter().map(|(mut statement, count)| {
            if count > 0 {
                statement.remarks.push(Remark::NotBooked { count });
            }
            statement
        });
        finished.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_cut_as_csv_cuts_it_within_the_statement_s_limits() {
        let read = rows("a,b\n\nc,\"d\ne\"\nf", Delimiter::Comma, &Limits::default()).unwrap();
        let lines: Vec<usize> = read.iter().map(Row::line).collect();
        assert_eq!(lines, [1, 2, 3, 5]);
        assert_eq!(read[2].cells(), ["c", "d\ne"]);
        // A text is not held to the file's bytes again.
        let small = Limits::default().bytes(1);
        assert_eq!(
            rows("ab,cd", Delimiter::Comma, &small).map(|rows| rows.len()),
            Ok(1)
        );
    }

    #[test]
    fn each_refusal_of_csv_is_the_kind_this_crate_names_it() {
        let limits = Limits::default().line(4).lines(2).field(2);
        assert_eq!(
            rows("a\nb,\"c\nd\n", Delimiter::Comma, &Limits::default()),
            Err(Error::Malformed { line: 2 })
        );
        assert_eq!(
            rows("a\nb\nc", Delimiter::Comma, &limits),
            Err(Error::TooManyLines { limit: 2 })
        );
        assert_eq!(
            rows("ab\nab,cde", Delimiter::Comma, &limits.field(9)),
            Err(Error::LineTooLong { line: 2, limit: 4 })
        );
        assert_eq!(
            rows("ab\nab,cde", Delimiter::Comma, &limits.line(9)),
            Err(Error::FieldTooLong { line: 2, limit: 2 })
        );
        let cells = Limits::default().cells(3);
        assert_eq!(
            rows("a,b,c\nd,e,f,g", Delimiter::Comma, &cells),
            Err(Error::TooManyCells { line: 2, limit: 3 })
        );
        assert_eq!(
            rows(
                "a,b\nc,d",
                Delimiter::Comma,
                &Limits::default().file_cells(3)
            ),
            Err(Error::TooManyFileCells { limit: 3 })
        );
        // What a text already read cannot be refused for is named all the
        // same.
        let large = Reading::new()
            .limits(lunarlight_csv::Limits::new().bytes(0))
            .text("a");
        assert_eq!(large.map_err(refused), Err(Error::TooLarge { limit: 0 }));
        let not_text = Reading::new().read(b"\xFF");
        assert_eq!(not_text.map_err(refused), Err(Error::NotText));
    }
}

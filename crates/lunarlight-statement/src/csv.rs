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
//! A file that is not UTF-8 is read as Windows-1252.
//!
//! # What an entry's `raw` holds
//!
//! Under a named profile, every cell that holds anything, by its header
//! as the file writes it. Under a positional one, the same by its place:
//! `column_00` is the first cell of a row.

mod named;
mod positional;
mod profiles;
pub(crate) mod rows;

use crate::model::{Account, Entry, Remark, Statement};

pub use named::{Amounts, Denomination, Named};
pub use positional::Positional;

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

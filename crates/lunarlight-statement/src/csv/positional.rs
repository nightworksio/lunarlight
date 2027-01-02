//! Reading a CSV that names no columns, by where each fact stands.

use super::Filed;
use super::{Delimiter, Row, rows};
use crate::amount;
use crate::date;
use crate::error::Error;
use crate::limit::Options;
use crate::model::{Counterparty, Entry, Statement};
use crate::money::Currency;
use crate::text::{collapse, decode, stated};

/// Where a CSV without a header states each fact, by the place of its
/// cell in a row, counted from zero.
///
/// Nothing in such a file says what it is, so the profile is strict where
/// a [`Named`](super::Named) one can be loose: a row has one of the widths
/// the export is known to have, and an amount is written exactly as the
/// bank's software writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Positional<'a> {
    /// What separates the cells.
    pub delimiter: Delimiter,
    /// The first cells of the header row some versions of the export open
    /// with. A first row that starts with these is stepped over.
    pub header: &'a [&'a str],
    /// How many cells a row may have.
    pub widths: &'a [usize],
    /// How a day is written: `Y`, `M` and `D` each stand for one digit of
    /// the year, the month and the day, and any other character for itself.
    pub date_pattern: &'a str,
    /// The cell of the day a row was booked.
    pub booked: usize,
    /// The cell of the value date.
    pub value_date: Option<usize>,
    /// The cell of the customer's own account.
    pub own_account: Option<usize>,
    /// The cell of the counterparty's account.
    pub account: Option<usize>,
    /// The cell of the counterparty's name.
    pub name: Option<usize>,
    /// The cell of the row's currency.
    pub currency: Option<usize>,
    /// The currency of a row that names none.
    pub fallback: Currency,
    /// The cell of the amount, negative for money that left the account.
    pub amount: usize,
    /// The decimal separator of the amount.
    pub decimal: char,
    /// The cell of the bank's reference for the row.
    pub reference: Option<usize>,
    /// The cells that describe the payment, joined with ` / `.
    pub description: &'a [usize],
    /// The character some exports wrap a description in, on both sides,
    /// so a spreadsheet does not read it as a number.
    pub wrapper: Option<char>,
}

impl Positional<'_> {
    /// `cell` without the wrapper on both its sides, where it has both.
    fn unwrapped<'c>(&self, cell: &'c str) -> &'c str {
        let cell = cell.trim();
        let inside = self.wrapper.and_then(|wrapper| {
            cell.strip_prefix(wrapper)
                .and_then(|rest| rest.strip_suffix(wrapper))
        });
        inside.unwrap_or(cell)
    }

    /// Whether `row` opens with the header some versions of the export
    /// have.
    fn headed(&self, row: &Row) -> bool {
        let leading = row.cells().iter().map(|cell| cell.trim());
        !self.header.is_empty()
            && leading
                .take(self.header.len())
                .eq(self.header.iter().copied())
    }

    /// Whether `first` could be the first row of this export: its header,
    /// or a row of a width the export has with a day and an amount where
    /// the profile says they stand.
    pub(crate) fn recognises(&self, first: &Row) -> bool {
        let day = date::patterned(self.date_pattern, first.cell(self.booked).trim());
        let figure = amount::exact(first.cell(self.amount), self.decimal, self.fallback);
        let row = self.widths.contains(&first.cells().len()) && day.is_ok() && figure.is_ok();
        self.headed(first) || row
    }

    /// The account a row is of, and its entry.
    fn entry(&self, row: &Row) -> Result<(Option<String>, Entry), Error> {
        let line = row.line();
        let told = |column: Option<usize>| column.and_then(|column| stated(row.cell(column)));
        let day = |column: usize| {
            let written = stated(row.cell(column));
            let pattern = self.date_pattern;
            written.map(|written| date::patterned(pattern, &written).map_err(|flaw| flaw.at(line)))
        };
        let on = day(self.booked).ok_or(Error::NoDate { line })??;
        let currency = match told(self.currency) {
            None => self.fallback,
            Some(named) => Currency::new(&named).ok_or(Error::BadCurrency { line })?,
        };
        let amount = amount::exact(row.cell(self.amount), self.decimal, currency);
        let mut entry = Entry::new(on, amount.map_err(|flaw| flaw.at(line))?);
        entry.value_date = self.value_date.and_then(day).transpose()?;
        entry.counterparty = Counterparty {
            name: told(self.name),
            account: told(self.account),
            bic: None,
        }
        .or_none();
        let described = self
            .description
            .iter()
            .map(|column| collapse(self.unwrapped(row.cell(*column))));
        let described: Vec<String> = described.filter(|part| !part.is_empty()).collect();
        entry.remittance = stated(&described.join(" / "));
        entry.bank_reference = told(self.reference);
        for (at, cell) in row.cells().iter().enumerate() {
            entry.note(&format!("column_{at:02}"), cell);
        }
        Ok((told(self.own_account), entry))
    }

    /// Reads a file by this profile into one statement per account of the
    /// customer's.
    ///
    /// # Errors
    ///
    /// [`Error::NotThisFormat`] when the first row is neither the header
    /// nor of a width the export has, [`Error::RaggedRow`] for a later row
    /// of another width, [`Error::NotText`] for UTF-16 with half of a
    /// surrogate pair or of a code unit in it, an error of a limit when the
    /// file passes one, and otherwise the error of the cell that could not
    /// be read, with its line.
    pub fn read(&self, bytes: &[u8], options: &Options) -> Result<Vec<Statement>, Error> {
        options.limits.admit(bytes)?;
        let text = decode(bytes)?;
        let rows = rows(&text, self.delimiter, &options.limits)?;
        let mut rows = rows.iter().filter(|row| !row.is_blank()).peekable();
        let headed = rows.next_if(|first| self.headed(first));
        let first = rows
            .peek()
            .is_some_and(|first| self.widths.contains(&first.cells().len()));
        if !first && (headed.is_none() || rows.peek().is_some()) {
            return Err(Error::NotThisFormat);
        }
        let mut filed = Filed::default();
        for (count, row) in rows.enumerate() {
            // Fewer rows than bytes, so one more is never past `usize`.
            options.limits.admit_entries(count.saturating_add(1))?;
            if !self.widths.contains(&row.cells().len()) {
                return Err(Error::RaggedRow { line: row.line() });
            }
            let (own, entry) = self.entry(row)?;
            filed.file(own.as_deref(), Some(entry));
        }
        Ok(filed.finish())
    }
}

#[cfg(test)]
mod tests;

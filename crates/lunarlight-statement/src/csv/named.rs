//! Reading a CSV whose first row names its columns.

use super::Filed;
use super::rows::{Row, rows};
use crate::amount;
use crate::ceiling::Options;
use crate::date;
use crate::error::Error;
use crate::model::{Counterparty, Entry, Statement};
use crate::money::{Currency, Money};
use crate::text::{collapse, decode, stated};

/// How a file states the amount of a row and which way it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amounts<'a> {
    /// One column, negative for money that left the account.
    Signed(&'a str),
    /// A column for money out and a column for money in, one of them
    /// filled on each row.
    DebitCredit {
        /// The column of money that left the account.
        debit: &'a str,
        /// The column of money that came in.
        credit: &'a str,
    },
    /// A column for the amount and a column that says which way it went.
    Indicated {
        /// The column of the amount, whose own sign is set aside.
        amount: &'a str,
        /// The column that says which way.
        indicator: &'a str,
        /// What that column holds for money that left the account, in
        /// either case.
        debit: &'a str,
        /// What it holds for money that came in. `None` when anything but
        /// `debit` is money in.
        credit: Option<&'a str>,
    },
}

/// Which currency a file's amounts are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denomination<'a> {
    /// Every row is in this currency, which the file does not repeat.
    Fixed(Currency),
    /// Each row names its currency in this column.
    Column(&'a str),
}

/// Where a CSV with a header states each fact, by the names in its header.
///
/// A header is matched without regard to case or to the spaces in it, so
/// `Naam / Omschrijving` and `naam/omschrijving` are one column. Every
/// column a profile names has to be in the header: a file without one of
/// the `signature` is some other export, and a file without one of the
/// rest is this export in a version the profile does not describe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Named<'a> {
    /// What separates the cells.
    pub delimiter: char,
    /// The columns that tell this export from every other.
    pub signature: &'a [&'a str],
    /// The column of the day a row was booked.
    pub date: &'a str,
    /// How a day is written: `Y`, `M` and `D` each stand for one digit of
    /// the year, the month and the day, `#` for a digit of something else,
    /// such as the time, and any other character for itself.
    pub date_pattern: &'a str,
    /// The column of the value date, written the same way.
    pub value_date: Option<&'a str>,
    /// How the amount is stated.
    pub amounts: Amounts<'a>,
    /// The decimal separator, `.` or `,`. The other of the two may group
    /// thousands.
    pub decimal: char,
    /// Which currency the amounts are in.
    pub currency: Denomination<'a>,
    /// The column of what the bank charged for the row, which the account
    /// moved by on top of the amount.
    pub fee: Option<&'a str>,
    /// The columns that describe the payment, joined with ` / `.
    pub description: &'a [&'a str],
    /// The column of the counterparty's name.
    pub name: Option<&'a str>,
    /// The column of the counterparty's account.
    pub account: Option<&'a str>,
    /// The column of the customer's own account, in a file that holds
    /// several.
    pub own_account: Option<&'a str>,
    /// The column of the bank's reference for the row.
    pub reference: Option<&'a str>,
    /// The column of the bank's own word for what kind of row it is.
    pub kind: Option<&'a str>,
    /// The column of a row's state and the states of a row that is
    /// booked. A row in any other state is left out and counted, and a row
    /// with no state is booked.
    pub state: Option<(&'a str, &'a [&'a str])>,
}

/// A header as it is matched: lower case, without whitespace.
fn normal(header: &str) -> String {
    header.split_whitespace().collect::<String>().to_lowercase()
}

/// The columns of a file, by their normalised header.
struct Columns(Vec<String>);

impl Columns {
    fn find(&self, name: &str) -> Option<usize> {
        let wanted = normal(name);
        self.0.iter().position(|known| *known == wanted)
    }

    /// Where the column `name` stands.
    fn index(&self, name: &str) -> Result<usize, Error> {
        self.find(name).ok_or_else(|| Error::MissingColumn {
            name: name.to_owned(),
        })
    }

    /// Where the column a profile may name stands.
    fn optional(&self, name: Option<&str>) -> Result<Option<usize>, Error> {
        name.map(|name| self.index(name)).transpose()
    }

    /// Whether two columns have one name. A blank header names nothing.
    fn doubled(&self) -> bool {
        let named = || self.0.iter().filter(|name| !name.is_empty());
        named()
            .enumerate()
            .any(|(at, name)| named().take(at).any(|before| before == name))
    }
}

/// How the amount of a row is found, with its columns located.
enum Figures {
    Signed(usize),
    DebitCredit(usize, usize),
    Indicated {
        amount: usize,
        indicator: usize,
        /// What the indicator holds for money out, in lower case.
        debit: String,
        /// What it holds for money in, in lower case.
        credit: Option<String>,
    },
}

/// A profile with every column it names located in one file's header.
struct Layout<'a> {
    profile: &'a Named<'a>,
    headers: &'a [String],
    date: usize,
    value_date: Option<usize>,
    figures: Figures,
    currency: Option<usize>,
    fee: Option<usize>,
    description: Vec<usize>,
    name: Option<usize>,
    account: Option<usize>,
    own_account: Option<usize>,
    reference: Option<usize>,
    kind: Option<usize>,
    state: Option<usize>,
}

impl Layout<'_> {
    /// What a cell that may be blank states.
    fn told(row: &Row, column: Option<usize>) -> Option<String> {
        stated(row.cell(column?))
    }

    /// The amount of `row`, signed as it moved the account.
    fn amount(&self, row: &Row, currency: Currency) -> Result<Money, Error> {
        let line = row.line;
        let figure = |column: usize| {
            amount::loose(row.cell(column), self.profile.decimal, currency)
                .map_err(|flaw| flaw.at(line))
        };
        match &self.figures {
            Figures::Signed(column) => figure(*column),
            Figures::DebitCredit(debit, credit) => {
                let filled = |column: usize| stated(row.cell(column)).map(|_| figure(column));
                let (debit, credit) = (filled(*debit).transpose()?, filled(*credit).transpose()?);
                let size = |side: Option<Money>| side.map_or(0, |money| money.minor().abs());
                let (out, into) = (size(debit), size(credit));
                // A row with both filled says the money went both ways,
                // and a row with neither says nothing happened.
                if (out != 0 && into != 0) || (debit.is_none() && credit.is_none()) {
                    return Err(Error::BadAmount { line });
                }
                into.checked_sub(out)
                    .and_then(|minor| Money::new(minor, currency))
                    .ok_or(Error::AmountOutOfRange { line })
            }
            Figures::Indicated {
                amount,
                indicator,
                debit,
                credit,
            } => {
                let says = row.cell(*indicator).trim().to_lowercase();
                let out = says == *debit;
                if !out && credit.as_ref().is_some_and(|credit| says != *credit) {
                    return Err(Error::BadDirection { line });
                }
                Ok(figure(*amount)?.directed(out))
            }
        }
    }

    /// The account a row is of, and its entry, or no entry for a row the
    /// bank has not booked.
    fn entry(&self, row: &Row) -> Result<(Option<String>, Option<Entry>), Error> {
        let line = row.line;
        let own = Self::told(row, self.own_account);
        let booked = self.profile.state.zip(Self::told(row, self.state));
        if booked.is_some_and(|((_, booked), state)| !booked.contains(&state.as_str())) {
            return Ok((own, None));
        }
        let day = |column: usize| {
            let written = stated(row.cell(column));
            let pattern = self.profile.date_pattern;
            written.map(|written| date::patterned(pattern, &written).map_err(|flaw| flaw.at(line)))
        };
        let on = day(self.date).ok_or(Error::NoDate { line })??;
        let currency = match (self.profile.currency, self.currency) {
            (Denomination::Fixed(currency), _) => currency,
            (Denomination::Column(_), column) => {
                let named = Self::told(row, column).unwrap_or_default();
                Currency::new(&named).ok_or(Error::BadCurrency { line })?
            }
        };
        let amount = self.amount(row, currency)?;
        let mut entry = Entry::new(on, amount);
        entry.value_date = self.value_date.and_then(day).transpose()?;
        if let Some(fee) = Self::told(row, self.fee) {
            let fee = amount::loose(&fee, self.profile.decimal, currency);
            let fee = fee.map_err(|flaw| flaw.at(line))?;
            let moved = amount.minor().checked_sub(fee.minor());
            let moved = moved.and_then(|minor| Money::new(minor, currency));
            let moved = moved.ok_or(Error::AmountOutOfRange { line })?;
            entry.settled = (fee.minor() != 0).then_some(moved);
        }
        entry.counterparty = Counterparty {
            name: Self::told(row, self.name),
            account: Self::told(row, self.account),
            bic: None,
        }
        .or_none();
        let described = self
            .description
            .iter()
            .filter_map(|column| Self::told(row, Some(*column)));
        let described: Vec<String> = described.map(|part| collapse(&part)).collect();
        entry.remittance = stated(&described.join(" / "));
        entry.bank_reference = Self::told(row, self.reference);
        entry.kind = Self::told(row, self.kind);
        for (header, cell) in self.headers.iter().zip(&row.cells) {
            entry.note(header.trim(), cell);
        }
        Ok((own, Some(entry)))
    }
}

impl Named<'_> {
    /// Whether `header` has every column of the signature, of which
    /// there has to be one: a profile that names no signature recognises
    /// nothing.
    pub(crate) fn recognises(&self, header: &Row) -> bool {
        let columns = Columns(header.cells.iter().map(|cell| normal(cell)).collect());
        !self.signature.is_empty()
            && self
                .signature
                .iter()
                .all(|name| columns.find(name).is_some())
    }

    /// Every column the profile names, located in `header`.
    fn layout<'a>(&'a self, header: &'a Row) -> Result<Layout<'a>, Error> {
        let columns = Columns(header.cells.iter().map(|cell| normal(cell)).collect());
        if !self
            .signature
            .iter()
            .all(|name| columns.find(name).is_some())
        {
            return Err(Error::NotThisFormat);
        }
        if columns.doubled() {
            return Err(Error::DuplicateColumn);
        }
        let figures = match self.amounts {
            Amounts::Signed(column) => Figures::Signed(columns.index(column)?),
            Amounts::DebitCredit { debit, credit } => {
                Figures::DebitCredit(columns.index(debit)?, columns.index(credit)?)
            }
            Amounts::Indicated {
                amount,
                indicator,
                debit,
                credit,
            } => Figures::Indicated {
                amount: columns.index(amount)?,
                indicator: columns.index(indicator)?,
                debit: debit.to_lowercase(),
                credit: credit.map(str::to_lowercase),
            },
        };
        let currency = match self.currency {
            Denomination::Fixed(_) => None,
            Denomination::Column(column) => Some(columns.index(column)?),
        };
        let description = self.description.iter().map(|column| columns.index(column));
        Ok(Layout {
            profile: self,
            headers: &header.cells,
            date: columns.index(self.date)?,
            value_date: columns.optional(self.value_date)?,
            figures,
            currency,
            fee: columns.optional(self.fee)?,
            description: description.collect::<Result<_, _>>()?,
            name: columns.optional(self.name)?,
            account: columns.optional(self.account)?,
            own_account: columns.optional(self.own_account)?,
            reference: columns.optional(self.reference)?,
            kind: columns.optional(self.kind)?,
            state: columns.optional(self.state.map(|(column, _)| column))?,
        })
    }

    /// Reads a file by this profile into one statement per account of the
    /// customer's.
    ///
    /// # Errors
    ///
    /// [`Error::NotThisFormat`] when the header lacks a column of the
    /// signature, [`Error::MissingColumn`] when it lacks another the
    /// profile names, [`Error::DuplicateColumn`] when it names one twice,
    /// [`Error::RaggedRow`] for a row that is not as wide as the header,
    /// an error of a ceiling when the file passes one, and otherwise the
    /// error of the cell that could not be read, with its line.
    pub fn read(&self, bytes: &[u8], options: &Options) -> Result<Vec<Statement>, Error> {
        options.ceilings.admit(bytes)?;
        let text = decode(bytes);
        let rows = rows(&text, self.delimiter, &options.ceilings)?;
        let mut rows = rows.iter().filter(|row| !row.blank());
        let header = rows.next().ok_or(Error::NotThisFormat)?;
        let layout = self.layout(header)?;
        let mut filed = Filed::default();
        for (count, row) in rows.enumerate() {
            // Fewer rows than bytes, so one more is never past `usize`.
            options.ceilings.admit_entries(count.saturating_add(1))?;
            if row.cells.len() != header.cells.len() {
                return Err(Error::RaggedRow { line: row.line });
            }
            let (own, entry) = layout.entry(row)?;
            filed.file(own.as_deref(), entry);
        }
        Ok(filed.finish())
    }
}

#[cfg(test)]
mod tests;

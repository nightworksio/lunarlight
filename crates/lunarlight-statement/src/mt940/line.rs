//! Reading a statement line, field 61.
//!
//! The field packs a movement into one line without separators:
//! `2602050205C11,67NTRF150034222143//BANKREF`, which is a value date, an
//! optional entry date, the direction, the amount, a transaction type, the
//! customer's reference and after `//` the bank's. A second line may add
//! supplementary details.

use jiff::civil::Date;

use crate::amount;
use crate::date;
use crate::error::Flaw;
use crate::money::{Currency, Money};
use crate::text::stated;

/// The most characters of the customer's reference. SWIFT allows sixteen.
/// Dutch banks carry the whole SEPA end-to-end reference here, which runs
/// to thirty-four, and a reader that stopped at sixteen refused their
/// files.
const MOST_CUSTOMER_REFERENCE: usize = 34;

/// The most characters of the bank's reference.
const MOST_BANK_REFERENCE: usize = 16;

/// The most characters of the supplementary details on the second line.
const MOST_SUPPLEMENTARY: usize = 34;

/// What a statement line states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    /// The value date.
    pub value: Date,
    /// The day the bank booked the entry, where the line states it.
    pub entry: Option<Date>,
    /// `C`, `D`, `RC` or `RD`.
    pub status: &'static str,
    /// The amount, signed as it moved the account.
    pub amount: Money,
    /// The transaction type, such as `NTRF`.
    pub kind: Option<String>,
    /// The customer's reference.
    pub customer: Option<String>,
    /// The bank's reference.
    pub bank: Option<String>,
    /// The supplementary details.
    pub supplementary: Option<String>,
}

/// What is wrong with a statement line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The line is not shaped as field 61 is.
    Shape,
    /// A date or the amount on it is wrong.
    Value(Flaw),
}

impl From<Flaw> for Refusal {
    fn from(flaw: Flaw) -> Self {
        Self::Value(flaw)
    }
}

/// What is left of a line, read from the front.
struct Rest<'a>(&'a str);

impl<'a> Rest<'a> {
    /// The next `count` characters when every one of them is `wanted`.
    fn exactly(&mut self, count: usize, wanted: impl Fn(char) -> bool) -> Option<&'a str> {
        let end = self
            .0
            .char_indices()
            .nth(count)
            .map_or(self.0.len(), |(at, _)| at);
        let (taken, rest) = self.0.split_at_checked(end)?;
        (taken.chars().count() == count && taken.chars().all(wanted)).then(|| {
            self.0 = rest;
            taken
        })
    }

    /// Up to `most` of the next characters, for as long as they are
    /// `wanted`.
    fn up_to(&mut self, most: usize, wanted: impl Fn(char) -> bool) -> &'a str {
        let matching = self
            .0
            .char_indices()
            .take(most)
            .take_while(|(_, found)| wanted(*found));
        let end = matching
            .last()
            // The end of a character of the text is in the text.
            .map_or(0, |(at, found)| at.saturating_add(found.len_utf8()));
        let (taken, rest) = self.0.split_at_checked(end).unwrap_or(("", self.0));
        self.0 = rest;
        taken
    }

    /// Steps over `literal` when the line continues with it.
    fn skip(&mut self, literal: &str) -> bool {
        self.0.strip_prefix(literal).is_some_and(|rest| {
            self.0 = rest;
            true
        })
    }
}

fn digit(found: char) -> bool {
    found.is_ascii_digit()
}

/// `C`, `D`, `RC` or `RD` off the front of the line, and whether it took
/// money out of the account. A reversed debit gives money back, and a
/// reversed credit takes it.
fn status(rest: &mut Rest<'_>) -> Option<(&'static str, bool)> {
    [("RC", true), ("RD", false), ("C", false), ("D", true)]
        .into_iter()
        .find(|(status, _)| rest.skip(status))
}

/// The four characters of a transaction type: a capital, then three of
/// capitals, digits and spaces.
fn kind<'a>(rest: &mut Rest<'a>) -> Option<&'a str> {
    let mut ahead = Rest(rest.0);
    ahead.exactly(1, |found| found.is_ascii_uppercase())?;
    ahead.exactly(3, |found| {
        found.is_ascii_uppercase() || digit(found) || found == ' '
    })?;
    rest.exactly(4, |_| true)
}

/// Reads the content of a field 61 whose amounts are in `currency`, for a
/// file read in the year `around`.
pub(crate) fn parse(content: &str, currency: Currency, around: i16) -> Result<Line, Refusal> {
    let mut rest = Rest(content.trim());
    let value_digits = rest.exactly(6, digit).ok_or(Refusal::Shape)?;
    let entry_digits = rest.exactly(4, digit);
    let (status, debit) = status(&mut rest).ok_or(Refusal::Shape)?;
    // The funds code: the third letter of the currency, where the bank
    // repeats it.
    rest.exactly(1, |found| found.is_ascii_uppercase());
    let whole = rest.up_to(usize::MAX, digit);
    let fraction = if rest.skip(",") {
        rest.up_to(3, digit)
    } else {
        ""
    };
    if whole.is_empty() {
        return Err(Refusal::Shape);
    }
    let kind = kind(&mut rest);
    let customer = rest.up_to(MOST_CUSTOMER_REFERENCE, |found| {
        found != '/' && found != '\n'
    });
    let bank = if rest.skip("//") {
        rest.up_to(MOST_BANK_REFERENCE, |found| found != '\n')
    } else {
        ""
    };
    let supplementary = if rest.skip("\n") {
        rest.up_to(MOST_SUPPLEMENTARY, |found| found != '\n')
    } else {
        ""
    };
    if !rest.0.is_empty() {
        return Err(Refusal::Shape);
    }

    let value = date::swift(value_digits, around)?;
    let entry = entry_digits
        .map(|digits| entry_date(digits, value))
        .transpose()?;
    let amount = amount::swift(&format!("{whole},{fraction}"), currency)?.directed(debit);
    Ok(Line {
        value,
        entry,
        status,
        amount,
        kind: kind.and_then(stated),
        customer: stated(customer),
        bank: stated(bank),
        supplementary: stated(supplementary),
    })
}

/// The entry date `MMDD` in the year the value date puts it in.
fn entry_date(digits: &str, value: Date) -> Result<Date, Flaw> {
    let (month, day) = digits.split_at_checked(2).ok_or(Flaw::Date)?;
    let (month, day) = (date::two(month)?, date::two(day)?);
    // A date's year is four digits, and the offset is one at most.
    let offset = date::entry_year_offset(month, value.month().into());
    let year = value.year().saturating_add(offset);
    date::day(year, month, day)
}

#[cfg(test)]
mod tests;

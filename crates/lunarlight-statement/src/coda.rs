//! Reading CODA, the coded statement of account of Belgian banks.
//!
//! The format is published by Febelfin, the Belgian federation of the
//! financial sector (<https://www.febelfin.be>), as "Coded statement of
//! account (CODA)"; this reader follows version 2.6 of it. A file is
//! lines of 128 characters, and the first character of a line says what
//! record it is: `0` opens a statement, `1` states the account and the old
//! balance, `2` is a movement in up to three parts, `3` adds information
//! to a movement, `8` states the new balance and `9` closes the statement.
//! Every field stands at a fixed place, and a place is counted from one
//! here as it is in the standard.
//!
//! # What is read
//!
//! - An amount is fifteen digits with three decimals, whatever the
//!   currency, and a sign beside it: `0` for a credit and `1` for a debit.
//! - A movement is booked on its entry date, or on its value date where
//!   the entry date is zeros.
//! - A movement the bank globalised is one total (detail number `0000`)
//!   followed by what it is made of. Where the details add up to the total
//!   each becomes an entry, and where they do not the total is booked once
//!   and whole, as the account moved by the total either way.
//! - A structured communication of type `101` or `102` is the Belgian
//!   payment reference, and is written as it is printed on a transfer
//!   form: `+++123/4567/89002+++`.
//!
//! # What an entry's `raw` holds
//!
//! `sequence` and `detail` (the movement's two numbers),
//! `statement_sequence`, `globalisation`, `structured_type` and
//! `structured_communication`, `r_transaction`, `reason`,
//! `category_purpose`, `purpose`, `counterparty_currency`, `information`
//! (the text of the information records that follow the movement) and
//! `details` (how many a total that was booked whole is made of).

use jiff::civil::Date;

use crate::amount;
use crate::ceiling::Options;
use crate::date;
use crate::error::Error;
use crate::model::{Account, Balance, Direction, Entry, Period, Statement};
use crate::money::{Currency, Money};
use crate::text::{collapse, decode, reference, stated};

/// How long a record is.
pub(crate) const WIDTH: usize = 128;

/// The detail number of a movement that is not a detail of another.
const MAIN: &str = "0000";

/// The types of structured communication that carry a Belgian payment
/// reference.
const PAYMENT_REFERENCE: [&str; 2] = ["101", "102"];

/// One record of the file.
struct Record {
    characters: Vec<char>,
    line: usize,
}

impl Record {
    /// The characters at the places `from` to `to`, counted from one and
    /// both included. A line a tool trimmed is shorter than the standard
    /// says, and what it lacks is blank.
    fn field(&self, from: usize, to: usize) -> String {
        let taken = self.characters.iter().skip(from - 1).take(to + 1 - from);
        taken.collect()
    }

    /// The field at `from` to `to` without the blanks around it, or `None`
    /// when it is blank.
    fn told(&self, from: usize, to: usize) -> Option<String> {
        stated(&self.field(from, to))
    }

    /// The amount at `from`, fifteen digits, with its sign before it.
    fn amount(&self, from: usize, currency: Currency) -> Result<Money, Error> {
        let line = self.line;
        let debit = match self.field(from - 1, from - 1).as_str() {
            "0" => false,
            "1" => true,
            _ => return Err(Error::BadDirection { line }),
        };
        let read = amount::thousandths(&self.field(from, from + 14), currency);
        Ok(read.map_err(|flaw| flaw.at(line))?.directed(debit))
    }

    /// The day at `from`, six digits, or `None` where they are zeros.
    fn day(&self, from: usize, around: i16) -> Result<Option<Date>, Error> {
        let written = self.field(from, from + 5);
        if written == "000000" {
            return Ok(None);
        }
        date::coda(&written, around)
            .map(Some)
            .map_err(|flaw| flaw.at(self.line))
    }
}

/// An account as a record writes it in thirty-seven characters: the
/// number, and the currency after it. `structure` says which of the four
/// layouts the zone has.
fn account(zone: &str, structure: char) -> (Option<String>, Option<String>) {
    let cut = |from: usize, to: usize| {
        let taken: String = zone.chars().skip(from).take(to - from).collect();
        stated(&taken)
    };
    match structure {
        // A Belgian number of twelve digits, and its currency after a blank.
        '0' => (cut(0, 12), cut(13, 16)),
        // An IBAN of a Belgian account is thirty-one characters wide here.
        '2' => (cut(0, 31), cut(34, 37)),
        _ => (cut(0, 34), cut(34, 37)),
    }
}

/// A movement being put together from its records.
struct Movement {
    entry: Entry,
    detail: String,
    structured: bool,
    communication: String,
    information: String,
}

impl Movement {
    /// The entry, with its communication read now that all of it is here.
    fn entry(mut self) -> Entry {
        let communication = self.communication.trim_end();
        if self.structured {
            let (kind, rest) = communication
                .split_at_checked(3)
                .unwrap_or((communication, ""));
            let digits: String = rest.chars().take(12).collect();
            let numbered = digits.len() == 12 && digits.bytes().all(|digit| digit.is_ascii_digit());
            if PAYMENT_REFERENCE.contains(&kind) && numbered {
                let (first, rest) = digits.split_at_checked(3).unwrap_or_default();
                let (second, third) = rest.split_at_checked(4).unwrap_or_default();
                self.entry.remittance = Some(format!("+++{first}/{second}/{third}+++"));
            }
            self.entry.note("structured_type", kind);
            self.entry.note("structured_communication", rest);
        } else {
            self.entry.remittance = stated(&collapse(communication));
        }
        self.entry.note("information", &collapse(&self.information));
        self.entry
    }
}

/// One statement being put together.
struct Open {
    statement: Statement,
    currency: Option<Currency>,
    /// Each movement that is not a detail, with the details after it.
    groups: Vec<Vec<Movement>>,
}

impl Open {
    /// The statement, with each group of movements booked as its details
    /// where they add up to it, and as its total where they do not.
    fn close(mut self) -> Statement {
        for mut group in self.groups {
            let sum = |movements: &[Movement]| -> i128 {
                movements
                    .iter()
                    .map(|movement| i128::from(movement.entry.amount.minor()))
                    .sum()
            };
            let details = group.split_off(1);
            let adds_up = !details.is_empty() && sum(&details) == sum(&group);
            let count = details.len();
            let booked = if adds_up { details } else { group };
            for movement in booked {
                let mut entry = movement.entry();
                if !adds_up && count > 0 {
                    entry.note("details", &count.to_string());
                }
                self.statement.entries.push(entry);
            }
        }
        let balances = self.statement.opening.zip(self.statement.closing);
        self.statement.period = balances.map(|(opening, closing)| Period {
            from: opening.date,
            to: closing.date,
        });
        self.statement
    }
}

/// A file being read into its statements.
struct Reading<'a> {
    options: &'a Options,
    open: Option<Open>,
    done: Vec<Statement>,
    entries: usize,
}

impl Reading<'_> {
    /// The statement a record belongs to, which the `1` record opened.
    fn current(&mut self, line: usize) -> Result<(&mut Open, Currency), Error> {
        let open = self
            .open
            .as_mut()
            .filter(|open| open.statement.account.is_some());
        let open = open.ok_or(Error::NoAccount { line })?;
        let currency = open.currency.ok_or(Error::NoCurrency { line })?;
        Ok((open, currency))
    }

    /// The movement the records after a `2.1` add to.
    fn last(&mut self, line: usize) -> Result<&mut Movement, Error> {
        let (open, _) = self.current(line)?;
        let last = open.groups.last_mut().and_then(|group| group.last_mut());
        last.ok_or(Error::Malformed { line })
    }

    /// Record `1`: the account, and the balance the statement opens on.
    fn old_balance(&mut self, record: &Record) -> Result<(), Error> {
        let line = record.line;
        let structure = record.characters.get(1).copied().unwrap_or(' ');
        let (number, currency) = account(&record.field(6, 42), structure);
        let number = number.ok_or(Error::NoAccount { line })?;
        let currency = currency.as_deref().and_then(Currency::new);
        let currency = currency.ok_or(Error::BadCurrency { line })?;
        let amount = record.amount(44, currency)?;
        let date = record
            .day(59, self.options.year)?
            .ok_or(Error::NoDate { line })?;
        let mut statement = Statement {
            account: Some(Account {
                number,
                currency: Some(currency),
            }),
            sequence: record.told(3, 5),
            opening: Some(Balance { amount, date }),
            ..Statement::default()
        };
        // The header before this record opened a statement that has only
        // its reference so far. One that already has its account is
        // another statement, which a file without a trailer never closed.
        let before = self.open.take();
        let (headed, unclosed) = match before {
            Some(open) if open.statement.account.is_none() => (Some(open), None),
            other => (None, other),
        };
        self.done.extend(unclosed.map(Open::close));
        statement.id = headed.and_then(|open| open.statement.id);
        self.open = Some(Open {
            statement,
            currency: Some(currency),
            groups: Vec::new(),
        });
        Ok(())
    }

    /// Record `2.1`: a movement.
    fn movement(&mut self, record: &Record) -> Result<(), Error> {
        let (line, around) = (record.line, self.options.year);
        self.entries += 1;
        self.options.ceilings.admit_entries(self.entries)?;
        let (open, currency) = self.current(line)?;
        let amount = record.amount(33, currency)?;
        let value = record.day(48, around)?;
        let booked = record
            .day(116, around)?
            .or(value)
            .ok_or(Error::NoDate { line })?;
        let mut entry = Entry::new(booked, amount);
        if record.field(32, 32) == "1" {
            entry.direction = Direction::Debit;
        }
        entry.value_date = value;
        entry.bank_reference = record.told(11, 31);
        entry.kind = record.told(54, 61);
        let detail = record.field(7, 10);
        entry.note("sequence", &record.field(3, 6));
        entry.note("detail", &detail);
        entry.note("statement_sequence", &record.field(122, 124));
        entry.note("globalisation", &record.field(125, 125));
        let movement = Movement {
            entry,
            structured: record.field(62, 62) == "1",
            communication: record.field(63, 115),
            information: String::new(),
            detail,
        };
        match open.groups.last_mut().filter(|_| movement.detail != MAIN) {
            Some(group) => group.push(movement),
            None => open.groups.push(vec![movement]),
        }
        Ok(())
    }

    /// Records `2.2` and `2.3`: more about the movement before them.
    fn more(&mut self, record: &Record, article: char) -> Result<(), Error> {
        let movement = self.last(record.line)?;
        let mut counterparty = movement.entry.counterparty.take().unwrap_or_default();
        if article == '2' {
            movement.communication.push_str(&record.field(11, 63));
            movement.entry.end_to_end_id = reference(record.told(64, 98).as_deref());
            counterparty.bic = record.told(99, 109);
            movement
                .entry
                .note("r_transaction", &record.field(113, 113));
            movement.entry.note("reason", &record.field(114, 117));
            movement
                .entry
                .note("category_purpose", &record.field(118, 121));
            movement.entry.note("purpose", &record.field(122, 125));
        } else {
            // A Belgian number leaves the place after its twelve digits
            // blank, and an IBAN does not.
            let zone = record.field(11, 47);
            let structure = if zone.chars().nth(12) == Some(' ') {
                '0'
            } else {
                '3'
            };
            let (number, currency) = account(&zone, structure);
            counterparty.account = number;
            counterparty.name = record.told(48, 82);
            movement
                .entry
                .note("counterparty_currency", &currency.unwrap_or_default());
            movement.communication.push_str(&record.field(83, 125));
        }
        movement.entry.counterparty = counterparty.or_none();
        Ok(())
    }

    /// Record `3`: information about the movement before it.
    fn information(&mut self, record: &Record, article: char) -> Result<(), Error> {
        let text = match article {
            '1' => record.field(41, 113),
            '2' => record.field(11, 115),
            _ => record.field(11, 100),
        };
        let movement = self.last(record.line)?;
        movement.information.push_str(&text);
        Ok(())
    }

    /// Record `8`: the balance the statement closes on.
    fn new_balance(&mut self, record: &Record) -> Result<(), Error> {
        let (line, around) = (record.line, self.options.year);
        let (open, currency) = self.current(line)?;
        let amount = record.amount(43, currency)?;
        let date = record.day(58, around)?.ok_or(Error::NoDate { line })?;
        open.statement.closing = Some(Balance { amount, date });
        Ok(())
    }

    /// Files the open statement, if there is one.
    fn close(&mut self) {
        self.done.extend(self.open.take().map(Open::close));
    }

    fn read(&mut self, record: &Record) -> Result<(), Error> {
        let mut leading = record.characters.iter().copied();
        let (kind, article) = (leading.next().unwrap_or(' '), leading.next().unwrap_or(' '));
        match (kind, article) {
            ('0', _) => {
                self.close();
                let statement = Statement {
                    id: record.told(25, 34),
                    ..Statement::default()
                };
                self.open = Some(Open {
                    statement,
                    currency: None,
                    groups: Vec::new(),
                });
            }
            ('1', _) => self.old_balance(record)?,
            ('2', '1') => self.movement(record)?,
            ('2', '2' | '3') => self.more(record, article)?,
            ('3', '1' | '2' | '3') => self.information(record, article)?,
            ('8', _) => self.new_balance(record)?,
            ('9', _) => self.close(),
            // A free communication, and any record a later version adds,
            // says nothing about a movement.
            _ => {}
        }
        Ok(())
    }
}

/// Reads a CODA file into its statements, in the order of the file.
///
/// # Errors
///
/// [`Error::NotThisFormat`] when the first record is not a header,
/// [`Error::Malformed`] for a line longer than a record or a record that
/// continues a movement that is not there, [`Error::NoAccount`] for a
/// movement or a balance before the account is stated, an error of a
/// ceiling when the file passes one, and otherwise the error of the field
/// that could not be read, with its line.
pub fn read(bytes: &[u8], options: &Options) -> Result<Vec<Statement>, Error> {
    options.ceilings.admit(bytes)?;
    let text = decode(bytes);
    let mut reading = Reading {
        options,
        open: None,
        done: Vec::new(),
        entries: 0,
    };
    let mut headed = false;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        options.ceilings.admit_line(number, line)?;
        if line.trim().is_empty() {
            continue;
        }
        let record = Record {
            characters: line.chars().collect(),
            line: number,
        };
        // A header is a line of the record's width that opens with a zero.
        let opens = line.starts_with('0') && record.characters.len() > WIDTH / 2;
        if !(headed || opens) {
            return Err(Error::NotThisFormat);
        }
        headed = true;
        if record.characters.len() > WIDTH {
            return Err(Error::Malformed { line: number });
        }
        reading.read(&record)?;
    }
    if !headed {
        return Err(Error::NotThisFormat);
    }
    reading.close();
    Ok(reading.done)
}

#[cfg(test)]
mod tests;

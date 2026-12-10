//! Reading CODA, the coded statement of account of Belgian banks.
//!
//! The format is the standard "Coded statement of account (CODA)" of
//! Febelfin, the Belgian federation of the financial sector. This reader
//! follows its version 2.6
//! (<https://febelfin.be/media/pages/publicaties/2021/gecodeerde-berichtgeving-coda/cffe8cc691-1694763197/standard-coda-2.6-en.pdf>)
//! and its version 2.7
//! (<https://febelfin.be/media/pages/publicaties/2023/febelfin-standaarden-voor-online-bankieren/5d601609cd-1754302976/standard-coda-2.7-en.pdf>),
//! which lays every record out as 2.6 does and only adds two card schemes
//! to the structured communications `111`, `113` and `114`. Every place
//! below is counted from one, as the standard's annex I counts it.
//!
//! A file is records of 128 characters, and each ends in a digit, so a
//! line of any other width is not a record. The first character says what
//! a record is: `0` heads a statement, `1` states the account and the old
//! balance, `2` is a movement in up to three parts, `3` adds information
//! to a movement, `8` states the new balance, `4` is a free communication
//! and `9` is the trailer.
//!
//! # What is read
//!
//! - An amount is fifteen digits with three decimals, whatever the
//!   currency, and a sign before it: `0` for a credit and `1` for a debit.
//! - A movement is booked on its entry date, or on its value date where
//!   the entry date is zeros.
//! - The trailer counts the records `1`, `2`, `3` and `8` of its statement
//!   and sums, apart for debit and credit, "the amounts in type 2 records
//!   with detail number 0000". A statement that disagrees with its own
//!   trailer, or has none, is refused: it was cut or changed on the way.
//! - That sum is also the standard's word on what moves the account: the
//!   record with detail number `0000`. Every record after it with the same
//!   sequence number and a higher detail number is a part of it, and the
//!   first digit of the transaction code says what kind of part. A total
//!   (`1`, made by the customer, or `2`, made by the bank) is followed by
//!   the transactions it gathers (`5` after a `1`; `6` or `7` after a `2`,
//!   and a `9` details the `7` before it). Where those transactions add up
//!   to the total each becomes an entry, since each is a payment of its
//!   own. In every other case the record with detail number `0000` is the
//!   entry, once and whole: a simple amount (`0`), an amount the bank
//!   breaks down into its costs (`3`, with `8` for each part), a total
//!   that states no transactions, and a total they do not add up to.
//! - A detail whose record `0000` is not in the file is refused. The
//!   standard lets a bank send details apart, as a "separate application"
//!   whose balances are zeros; that is no statement of an account.
//! - A structured communication of type `101` or `102` is the Belgian
//!   payment reference, and is written as it is printed on a transfer
//!   form: `+++123/4567/89002+++`. One of type `100` is the creditor
//!   reference of ISO 11649, and is kept as it stands.
//! - The counterparty's account in record `2.3` has the layout of the
//!   payment it came from, which the record does not name. Its number is
//!   read up to the first blank, and its currency where a layout of the
//!   standard puts one.
//!
//! # What an entry's `raw` holds
//!
//! `sequence` and `detail` (the movement's two numbers),
//! `statement_sequence`, `globalisation` (the level the standard marks the
//! first and last record of a total with), `structured_type` and
//! `structured_communication`, `r_transaction`, `reason`,
//! `category_purpose`, `purpose`, `counterparty_currency`, `information`
//! (the text of the information records that follow the movement) and
//! `details` (how many records after an entry are parts of it).

use jiff::civil::Date;

use crate::amount;
use crate::date;
use crate::error::Error;
use crate::limit::Options;
use crate::model::{Account, Balance, Direction, Entry, Period, Statement};
use crate::money::{Currency, Money};
use crate::text::{decode, reference, stated};

mod group;

use group::{Group, Movement};

/// How long a record is.
const WIDTH: usize = 128;

/// The detail number of the record that moves the account.
const MAIN: &str = "0000";

/// The version code of the standard this reader follows, which a header
/// states at its last place.
const VERSION: char = '2';

/// Whether `line` is the header record every file opens with: a `0`, the
/// width of a record, and the version code at its end.
pub(crate) fn heads(line: &str) -> bool {
    line.starts_with('0') && line.ends_with(VERSION) && line.chars().count() == WIDTH
}

/// One record of the file.
struct Record {
    characters: Vec<char>,
    line: usize,
}

impl Record {
    /// The characters at the places `from` to `to`, counted from one and
    /// both included.
    /// Every place is a constant of the standard's layout, one or more and
    /// far below `usize::MAX`, so the arithmetic on them saturates nowhere.
    fn field(&self, from: usize, to: usize) -> String {
        let length = to.saturating_add(1).saturating_sub(from);
        let taken = self
            .characters
            .iter()
            .skip(from.saturating_sub(1))
            .take(length);
        taken.collect()
    }

    /// The field at `from` to `to` without the blanks around it, or `None`
    /// when it is blank.
    fn told(&self, from: usize, to: usize) -> Option<String> {
        stated(&self.field(from, to))
    }

    /// A sequence number of the statement, which is zeros where the bank
    /// keeps none.
    fn numbered(&self, from: usize, to: usize) -> Option<String> {
        self.told(from, to)
            .filter(|number| number.bytes().any(|digit| digit != b'0'))
    }

    /// The amount at `from`, fifteen digits, without a sign.
    fn figure(&self, from: usize, currency: Currency) -> Result<Money, Error> {
        let read = amount::thousandths(&self.field(from, from.saturating_add(14)), currency);
        read.map_err(|flaw| flaw.at(self.line))
    }

    /// The amount at `from` with the sign before it.
    fn amount(&self, from: usize, currency: Currency) -> Result<Money, Error> {
        let sign = from.saturating_sub(1);
        let debit = match self.field(sign, sign).as_str() {
            "0" => false,
            "1" => true,
            _ => return Err(Error::BadDirection { line: self.line }),
        };
        Ok(self.figure(from, currency)?.directed(debit))
    }

    /// The day at `from`, six digits, or `None` where they are zeros.
    fn day(&self, from: usize, around: i16) -> Result<Option<Date>, Error> {
        let written = self.field(from, from.saturating_add(5));
        if written == "000000" {
            return Ok(None);
        }
        date::coda(&written, around)
            .map(Some)
            .map_err(|flaw| flaw.at(self.line))
    }
}

/// The account a statement is of, as records `1` and `8` write it in
/// thirty-seven characters: the number, and the currency after it.
/// `structure` says which of the standard's four layouts the zone has, and
/// any other is `None`.
fn account(zone: &str, structure: &str) -> Option<(Option<String>, Option<String>)> {
    let cut = |from: usize, to: usize| {
        // Each cut is a constant of the layout, its end after its start.
        let taken: String = zone
            .chars()
            .skip(from)
            .take(to.saturating_sub(from))
            .collect();
        stated(&taken)
    };
    match structure {
        // A Belgian number of twelve digits, and its currency after a blank.
        "0" => Some((cut(0, 12), cut(13, 16))),
        // A foreign number, or the IBAN of a foreign account.
        "1" | "3" => Some((cut(0, 34), cut(34, 37))),
        // The IBAN of a Belgian account is thirty-one characters wide.
        "2" => Some((cut(0, 31), cut(34, 37))),
        _ => None,
    }
}

/// The account of the other side, as record `2.3` writes it. The record
/// does not say which layout the zone has, so the number is what stands
/// before the first blank, and the currency is where a layout puts one:
/// at the end of the zone, or after the blank that follows a Belgian
/// number of twelve characters.
fn other_account(zone: &str) -> (Option<String>, Option<String>) {
    let number: String = zone.chars().take_while(|place| *place != ' ').collect();
    let cut = |from: usize| stated(&zone.chars().skip(from).take(3).collect::<String>());
    let domestic = cut(13).filter(|_| number.chars().count() == 12);
    (stated(&number), cut(34).or(domestic))
}

/// One statement being put together.
struct Open {
    statement: Statement,
    /// The layout of the account's zone, and the account in it.
    structure: String,
    number: String,
    currency: Currency,
    groups: Vec<Group>,
    /// What the trailer has to state: the records of the statement, and
    /// what the records with detail number `0000` took out and brought in.
    records: usize,
    debit: i128,
    credit: i128,
}

impl Open {
    fn close(mut self) -> Statement {
        let entries = self.groups.into_iter().flat_map(Group::entries);
        self.statement.entries = entries.collect();
        let balances = self.statement.opening.zip(self.statement.closing);
        self.statement.period = balances.map(|(opening, closing)| Period {
            from: opening.date,
            to: closing.date,
        });
        self.statement
    }
}

/// What a header says of the statement it opens.
struct Header {
    /// The file reference, where the bank gives one.
    reference: Option<String>,
}

/// A file being read into its statements.
struct Reading<'a> {
    options: &'a Options,
    /// The header whose record `1` has yet to come.
    headed: Option<Header>,
    open: Option<Open>,
    done: Vec<Statement>,
    entries: usize,
}

impl Reading<'_> {
    /// The statement a record belongs to, which record `1` opened. The
    /// record is counted, as the trailer counts it.
    fn current(&mut self, line: usize) -> Result<&mut Open, Error> {
        let open = self.open.as_mut().ok_or(Error::NoAccount { line })?;
        // No more records than the file has lines.
        open.records = open.records.saturating_add(1);
        Ok(open)
    }

    /// The movement a `2.2`, `2.3` or `3` record adds to: the one before
    /// it, whose sequence and detail number it has to repeat.
    fn last(&mut self, record: &Record) -> Result<&mut Movement, Error> {
        let line = record.line;
        let open = self.current(line)?;
        let last = open.groups.last_mut().map(Group::last);
        last.filter(|movement| movement.numbers == record.field(3, 10))
            .ok_or(Error::Malformed { line })
    }

    /// Record `0`: the header, which only a trailer or the start of the
    /// file may come before.
    fn header(&mut self, record: &Record) -> Result<(), Error> {
        let line = record.line;
        let version = record.characters.last().copied();
        if self.headed.is_some() || self.open.is_some() || version != Some(VERSION) {
            return Err(Error::Malformed { line });
        }
        let reference = record.told(25, 34);
        self.headed = Some(Header { reference });
        Ok(())
    }

    /// Record `1`: the account, and the balance the statement opens on.
    fn old_balance(&mut self, record: &Record) -> Result<(), Error> {
        let line = record.line;
        let header = self.headed.take().ok_or(Error::Malformed { line })?;
        let structure = record.field(2, 2);
        let read = account(&record.field(6, 42), &structure);
        let (number, currency) = read.ok_or(Error::Malformed { line })?;
        let number = number.ok_or(Error::NoAccount { line })?;
        let currency = currency.as_deref().and_then(Currency::new);
        let currency = currency.ok_or(Error::BadCurrency { line })?;
        let amount = record.amount(44, currency)?;
        let date = record
            .day(59, self.options.year)?
            .ok_or(Error::NoDate { line })?;
        // The number of the coded statement goes up with every file. A
        // bank that keeps none there may still number its paper statement.
        let sequence = record.numbered(126, 128).or(record.numbered(3, 5));
        let statement = Statement {
            account: Some(Account {
                number: number.clone(),
                currency: Some(currency),
            }),
            id: header.reference,
            sequence,
            opening: Some(Balance { amount, date }),
            ..Statement::default()
        };
        self.open = Some(Open {
            statement,
            structure,
            number,
            currency,
            groups: Vec::new(),
            records: 1,
            debit: 0,
            credit: 0,
        });
        Ok(())
    }

    /// Record `2.1`: a movement.
    fn movement(&mut self, record: &Record) -> Result<(), Error> {
        let (line, around) = (record.line, self.options.year);
        // Counts of entries stop at the limit, far below `usize`.
        self.entries = self.entries.saturating_add(1);
        self.options.limits.admit_entries(self.entries)?;
        let open = self.current(line)?;
        let amount = record.amount(33, open.currency)?;
        let value = record.day(48, around)?;
        let booked = record
            .day(116, around)?
            .or(value)
            .ok_or(Error::NoDate { line })?;
        let mut entry = Entry::new(booked, amount);
        let debit = record.field(32, 32) == "1";
        if debit {
            entry.direction = Direction::Debit;
        }
        entry.value_date = value;
        entry.bank_reference = record.told(11, 31);
        entry.kind = record.told(54, 61);
        let (sequence, detail) = (record.field(3, 6), record.field(7, 10));
        entry.note("sequence", &sequence);
        entry.note("detail", &detail);
        entry.note("statement_sequence", &record.field(122, 124));
        entry.note("globalisation", &record.field(125, 125));
        let movement = Movement {
            entry,
            numbers: record.field(3, 10),
            kind: record.characters.get(53).copied().unwrap_or(' '),
            structured: record.field(62, 62) == "1",
            communication: record.field(63, 115),
            information: String::new(),
            details: 0,
        };
        if detail == MAIN {
            // Sums of `i64` amounts, as many as the entry limit allows,
            // stay far inside an `i128`.
            let moved = i128::from(amount.minor());
            if debit {
                open.debit = open.debit.saturating_sub(moved);
            } else {
                open.credit = open.credit.saturating_add(moved);
            }
            let parts = Vec::new();
            open.groups.push(Group {
                total: movement,
                parts,
            });
            return Ok(());
        }
        // A detail belongs to the record `0000` of its own sequence number,
        // and that record comes before it.
        let group = open.groups.last_mut();
        let group = group.filter(|group| group.total.numbers.starts_with(&sequence));
        group.ok_or(Error::Malformed { line })?.parts.push(movement);
        Ok(())
    }

    /// Records `2.2` and `2.3`: more about the movement before them.
    fn more(&mut self, record: &Record, article: char) -> Result<(), Error> {
        let movement = self.last(record)?;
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
            let (number, currency) = other_account(&record.field(11, 47));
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
        self.last(record)?.information.push_str(&text);
        Ok(())
    }

    /// Record `8`: the balance the statement closes on, of the account
    /// record `1` named.
    fn new_balance(&mut self, record: &Record) -> Result<(), Error> {
        let (line, around) = (record.line, self.options.year);
        let open = self.current(line)?;
        let named = account(&record.field(5, 41), &open.structure);
        let same = named.and_then(|(number, _)| number) == Some(open.number.clone());
        if !same {
            return Err(Error::Malformed { line });
        }
        let amount = record.amount(43, open.currency)?;
        let date = record.day(58, around)?.ok_or(Error::NoDate { line })?;
        open.statement.closing = Some(Balance { amount, date });
        Ok(())
    }

    /// Record `9`: the trailer, which the statement has to agree with
    /// before it is filed.
    fn trailer(&mut self, record: &Record) -> Result<(), Error> {
        let line = record.line;
        let open = self.open.take().ok_or(Error::NoAccount { line })?;
        let count = record.field(17, 22);
        let counted = count.bytes().all(|digit| digit.is_ascii_digit());
        let count: Option<usize> = count.parse().ok().filter(|_| counted);
        let count = count.ok_or(Error::Malformed { line })?;
        let debit = i128::from(record.figure(23, open.currency)?.minor());
        let credit = i128::from(record.figure(38, open.currency)?.minor());
        if (count, debit, credit) != (open.records, open.debit, open.credit) {
            return Err(Error::BadTotal { line });
        }
        self.done.push(open.close());
        Ok(())
    }

    fn read(&mut self, record: &Record) -> Result<(), Error> {
        let mut leading = record.characters.iter().copied();
        let (kind, article) = (leading.next().unwrap_or(' '), leading.next().unwrap_or(' '));
        match (kind, article) {
            ('0', _) => self.header(record),
            ('1', _) => self.old_balance(record),
            ('2', '1') => self.movement(record),
            ('2', '2' | '3') => self.more(record, article),
            ('3', '1'..='3') => self.information(record, article),
            ('8', _) => self.new_balance(record),
            ('9', _) => self.trailer(record),
            // A free communication says nothing about a movement, and the
            // trailer does not count it.
            ('4', _) => Ok(()),
            _ => Err(Error::Malformed { line: record.line }),
        }
    }
}

/// Reads a CODA file into its statements, in the order of the file.
///
/// # Errors
///
/// [`Error::NotThisFormat`] when the first record is not a header of
/// version 2. [`Error::Malformed`] for a line that is not 128 characters,
/// a record the standard does not have, a record out of its place, a
/// statement without its trailer, and a part or a detail whose movement is
/// not before it. [`Error::BadTotal`] when a statement disagrees with its
/// trailer. [`Error::NoAccount`] for a record before the account is
/// stated, [`Error::NotText`] for UTF-16 with half of a surrogate pair or
/// of a code unit in it, an error of a limit when the file passes one, and
/// otherwise the error of the field that could not be read, with its line.
pub fn read(bytes: &[u8], options: &Options) -> Result<Vec<Statement>, Error> {
    options.limits.admit(bytes)?;
    let text = decode(bytes)?;
    let mut reading = Reading {
        options,
        headed: None,
        open: None,
        done: Vec::new(),
        entries: 0,
    };
    let mut last = None;
    for (index, line) in text.lines().enumerate() {
        // Fewer lines than bytes, so one more is never past `usize`.
        let number = index.saturating_add(1);
        options.limits.admit_line(number, line)?;
        if line.trim().is_empty() {
            continue;
        }
        if last.is_none() && !heads(line) {
            return Err(Error::NotThisFormat);
        }
        last = Some(number);
        let record = Record {
            characters: line.chars().collect(),
            line: number,
        };
        if record.characters.len() != WIDTH {
            return Err(Error::Malformed { line: number });
        }
        reading.read(&record)?;
    }
    let line = last.ok_or(Error::NotThisFormat)?;
    // Every statement ends in its trailer, so one that is still open here
    // was cut short.
    if reading.headed.is_some() || reading.open.is_some() {
        return Err(Error::Malformed { line });
    }
    Ok(reading.done)
}

#[cfg(test)]
mod tests;

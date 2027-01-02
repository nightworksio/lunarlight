//! The one model every format is read into.
//!
//! CAMT, MT940, CODA and each bank's CSV say the same things about an
//! account in different words. A reader turns its format into these types
//! and adds nothing the file did not state: a field a format has no place
//! for is `None`, never a guess, and what a format states that the model
//! has no field for is kept by name in [`Entry::raw`].

use std::collections::BTreeMap;

use jiff::civil::Date;
use serde::Serialize;

use crate::money::{Currency, Money};

/// The account a statement is of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Account {
    /// The account's number as the file writes it: an IBAN where the bank
    /// uses one, and a domestic number or the bank's own identifier where it
    /// does not. It is not validated, because a statement is not refused for
    /// the checksum of the account it is about.
    pub number: String,
    /// The currency the account is held in, where the file states it apart
    /// from the currency of its balances.
    pub currency: Option<Currency>,
}

/// The days a statement covers, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Period {
    /// The first day.
    pub from: Date,
    /// The last day.
    pub to: Date,
}

/// What an account held at the start or the end of a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Balance {
    /// What the account held. A negative amount is a debit balance.
    pub amount: Money,
    /// The day the balance is of.
    pub date: Date,
}

/// Which way an entry moved the account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Money came into the account.
    Credit,
    /// Money left the account.
    Debit,
}

/// The other side of an entry.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[non_exhaustive]
pub struct Counterparty {
    /// Who it is, as the file names them.
    pub name: Option<String>,
    /// Their account: an IBAN, or the other identifier the file gives where
    /// the account has none, as a card scheme's or a domestic number is.
    pub account: Option<String>,
    /// The BIC of their bank.
    pub bic: Option<String>,
}

impl Counterparty {
    /// This counterparty, or `None` when the file said nothing about one.
    pub(crate) fn or_none(self) -> Option<Self> {
        (self != Self::default()).then_some(self)
    }
}

/// One movement on the account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Entry {
    /// The day the bank booked it. This is the day a statement files a row
    /// on, and the day a CSV of the same account carries.
    pub booked: Date,
    /// The day the money counts from for interest, where the file states
    /// one.
    pub value_date: Option<Date>,
    /// What the transaction was for, signed as it moved the account: money
    /// in is positive. It is in the currency the transaction was made in,
    /// which need not be the account's.
    pub amount: Money,
    /// Which way the account moved. It is the sign of `amount`, stated
    /// apart so an entry of nothing still says which way it pointed.
    pub direction: Direction,
    /// What the account itself moved by, where the file states that apart
    /// from `amount`: the converted leg of a foreign payment, or the amount
    /// with the bank's fee taken off. `None` when the account moved by
    /// `amount`.
    pub settled: Option<Money>,
    /// The other side, where the file names one.
    pub counterparty: Option<Counterparty>,
    /// The free text sent along with the payment.
    pub remittance: Option<String>,
    /// The reference the payer gave the payment, carried end to end. A
    /// placeholder a bank writes for "none given" is not a reference and is
    /// left out.
    pub end_to_end_id: Option<String>,
    /// The reference the account's own bank gave the entry.
    pub bank_reference: Option<String>,
    /// What kind of transaction the file says this is, in the file's own
    /// code or words. Reading a meaning into it is the application's work.
    pub kind: Option<String>,
    /// Everything else the file states about the entry, by the name the
    /// format gives it, sorted by that name. Each reader documents its
    /// names.
    pub raw: BTreeMap<String, String>,
}

impl Entry {
    /// An entry of `amount` booked on `booked`, with nothing else stated.
    /// The direction is the amount's sign, and an amount of nothing is a
    /// credit.
    #[must_use]
    pub fn new(booked: Date, amount: Money) -> Self {
        Self {
            booked,
            value_date: None,
            amount,
            direction: if amount.minor() < 0 {
                Direction::Debit
            } else {
                Direction::Credit
            },
            settled: None,
            counterparty: None,
            remittance: None,
            end_to_end_id: None,
            bank_reference: None,
            kind: None,
            raw: BTreeMap::new(),
        }
    }

    /// Records under `name` what the file states, unless it states nothing.
    pub(crate) fn note(&mut self, name: &str, value: &str) {
        if !value.trim().is_empty() {
            self.raw.insert(name.to_owned(), value.trim().to_owned());
        }
    }

    /// What the account moved by: [`settled`](Self::settled) where the file
    /// states it, and [`amount`](Self::amount) otherwise.
    #[must_use]
    pub fn moved(&self) -> Money {
        self.settled.unwrap_or(self.amount)
    }
}

/// Something a reader noticed that the model has no field for, and that a
/// caller reconciling the statement needs to know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Remark {
    /// The file states a closing balance the reader could not read. That is
    /// not the same fact as a file that states none, so `closing` is `None`
    /// and this says why.
    ClosingUnreadable,
    /// Entries the file lists and the bank has not booked, such as a
    /// pending card payment or a hold. They are not in the balances, so
    /// they are not in [`Statement::entries`].
    NotBooked {
        /// How many were left out.
        count: usize,
    },
    /// PayPal rows that convert a currency for a payment the file does not
    /// hold, because the export was cut between the two. Each is kept as an
    /// entry of its own.
    Orphaned {
        /// How many there are.
        count: usize,
    },
    /// PayPal payments that have conversion rows, where the file does not
    /// show which currency the wallet holds or what the payment came to in
    /// it. Each keeps the amount of its own row and states no `settled`.
    Unsettled {
        /// The line each payment starts on, in the order of the file.
        lines: Vec<usize>,
    },
    /// Rows the reader could not read and left out, so the entries are not
    /// everything the file holds.
    Unreadable {
        /// The line each row starts on, in the order of the file.
        lines: Vec<usize>,
    },
}

/// One statement of one account.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[non_exhaustive]
pub struct Statement {
    /// The account, where the file names it. A PayPal export and some
    /// single-account CSV exports do not.
    pub account: Option<Account>,
    /// The identifier the bank gave the statement.
    pub id: Option<String>,
    /// The statement's number in the bank's own sequence.
    pub sequence: Option<String>,
    /// The days the statement covers, where the file states them.
    pub period: Option<Period>,
    /// What the account held before the first entry.
    pub opening: Option<Balance>,
    /// What the account held after the last entry.
    pub closing: Option<Balance>,
    /// The entries, in the order of the file.
    pub entries: Vec<Entry>,
    /// What the reader noticed besides.
    pub remarks: Vec<Remark>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> Date {
        Date::new(2026, 2, 2).unwrap()
    }

    fn euros(minor: i64) -> Money {
        Money::new(minor, Currency::EUR).unwrap()
    }

    #[test]
    fn a_new_entry_points_the_way_its_amount_is_signed() {
        assert_eq!(Entry::new(day(), euros(-1)).direction, Direction::Debit);
        assert_eq!(Entry::new(day(), euros(1)).direction, Direction::Credit);
        assert_eq!(Entry::new(day(), euros(0)).direction, Direction::Credit);
        assert_eq!(Entry::new(day(), euros(5)).booked, day());
    }

    #[test]
    fn an_entry_moved_the_account_by_its_settled_amount_where_one_is_stated() {
        let mut entry = Entry::new(day(), euros(-10_000));
        assert_eq!(entry.moved(), euros(-10_000));
        entry.settled = Some(euros(-9250));
        assert_eq!(entry.moved(), euros(-9250));
    }

    #[test]
    fn a_note_is_kept_trimmed_and_a_blank_one_is_not_kept() {
        let mut entry = Entry::new(day(), euros(1));
        entry.note("status", " C ");
        entry.note("type", "   ");
        assert_eq!(
            entry.raw,
            BTreeMap::from([("status".to_owned(), "C".to_owned())])
        );
    }

    #[test]
    fn a_counterparty_nothing_is_known_of_is_none() {
        assert_eq!(Counterparty::default().or_none(), None);
        let named = Counterparty {
            name: Some("Bakkerij".to_owned()),
            ..Counterparty::default()
        };
        assert_eq!(named.clone().or_none(), Some(named));
    }

    #[test]
    fn a_statement_serialises_every_field_under_its_own_name() {
        let mut entry = Entry::new(day(), euros(-399));
        entry.value_date = Some(day());
        entry.counterparty = Some(Counterparty {
            name: Some("Bakkerij".to_owned()),
            account: None,
            bic: None,
        });
        let statement = Statement {
            account: Some(Account {
                number: "NL02".to_owned(),
                currency: Some(Currency::EUR),
            }),
            period: Some(Period {
                from: day(),
                to: day(),
            }),
            opening: Some(Balance {
                amount: euros(1000),
                date: day(),
            }),
            entries: vec![entry],
            remarks: vec![
                Remark::ClosingUnreadable,
                Remark::NotBooked { count: 2 },
                Remark::Orphaned { count: 1 },
                Remark::Unreadable { lines: vec![4] },
            ],
            ..Statement::default()
        };
        let expected = serde_json::json!({
            "account": { "number": "NL02", "currency": "EUR" },
            "id": null,
            "sequence": null,
            "period": { "from": "2026-02-02", "to": "2026-02-02" },
            "opening": { "amount": { "minor": 1000, "currency": "EUR" }, "date": "2026-02-02" },
            "closing": null,
            "entries": [{
                "booked": "2026-02-02",
                "value_date": "2026-02-02",
                "amount": { "minor": -399, "currency": "EUR" },
                "direction": "debit",
                "settled": null,
                "counterparty": { "name": "Bakkerij", "account": null, "bic": null },
                "remittance": null,
                "end_to_end_id": null,
                "bank_reference": null,
                "kind": null,
                "raw": {}
            }],
            "remarks": [
                "closing_unreadable",
                { "not_booked": { "count": 2 } },
                { "orphaned": { "count": 1 } },
                { "unreadable": { "lines": [4] } }
            ]
        });
        assert_eq!(serde_json::to_value(&statement).unwrap(), expected);
    }
}

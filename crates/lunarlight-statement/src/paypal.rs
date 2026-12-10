//! Reading the activity export of a PayPal account.
//!
//! PayPal writes one row per event and several events per payment: the
//! payment itself, a hold placed and released around it, and for a payment
//! in another currency two rows that convert the money. A ledger wants the
//! payment once, with what it cost the wallet. So the rows are rolled up:
//!
//! - A hold, an authorisation or a reserve moves nothing in the end. Those
//!   rows are left out and counted in [`Remark::NotBooked`].
//! - A conversion row belongs to the payment its `Reference Txn ID` names.
//!   The leg in the wallet's currency becomes the payment's `settled`, and
//!   the payment keeps the amount in the currency it was made in.
//! - Which currency the wallet holds is only ever what the file shows: a
//!   payment whose conversion has a leg in its own currency and one leg in
//!   another settled in that other, and where every such payment of the
//!   file names the same currency, that is the wallet for a payment whose
//!   own conversion is not whole. A payment the file decides nothing for
//!   keeps the amount of its row, states no `settled`, and its line is
//!   listed in [`Remark::Unsettled`]. So do two payments under one
//!   reference that conversion rows name, since nothing says which of the
//!   two was converted.
//! - A conversion row whose payment is not in the file, because the export
//!   was cut between the two, is kept as an entry of its own and counted in
//!   [`Remark::Orphaned`].
//! - A fee is an entry of its own, after the payment it was charged for,
//!   with the header of the fee column as its `kind`.
//! - A payment whose amount or day cannot be read is left out with its
//!   conversions, and its line is listed in [`Remark::Unreadable`]. The
//!   rest of the file is still what PayPal wrote.
//!
//! The export is written in the language of the account, headers and
//! event names included, so it is read by a language profile. Dutch is the
//! one this crate has. A row of an event the profile does not know refuses
//! the file: guessing whether an unknown event moved money is how a ledger
//! ends up wrong.
//!
//! The export states no account number, so the statement has no account,
//! and its running balance column is not a statement's balances, so it has
//! none of those either.
//!
//! # What an entry's `raw` holds
//!
//! Every cell of the payment's row that holds anything, by its header,
//! and `conversion_ids`, the transaction references of the conversion rows
//! folded into it.

use jiff::civil::Date;

use crate::amount;
use crate::csv::{Delimiter, Row, rows};
use crate::date;
use crate::error::Error;
use crate::limit::Options;
use crate::model::{Counterparty, Entry, Remark, Statement};
use crate::money::{Currency, Money};
use crate::text::{decode, stated};

/// The one header PayPal writes the same in every language.
const REFERENCE: &str = "Reference Txn ID";

/// The headers and event names of the export in one language.
struct Language {
    /// The headers that tell this language's export from any other file.
    signature: &'static [&'static str],
    date: &'static str,
    event: &'static str,
    currency: &'static str,
    gross: &'static str,
    fee: &'static str,
    net: &'static str,
    id: &'static str,
    name: &'static str,
    account: &'static str,
    /// The events that are a payment or a transfer in their own right.
    payments: &'static [&'static str],
    /// The events that convert one currency into another for a payment.
    conversions: &'static [&'static str],
    /// The events that set money aside and release it again.
    holds: &'static [&'static str],
}

const DUTCH: Language = Language {
    signature: &[
        "Datum",
        "Tijd",
        "Tijdzone",
        "Omschrijving",
        "Valuta",
        "Bruto",
        "Transactiereferentie",
        REFERENCE,
    ],
    date: "Datum",
    event: "Omschrijving",
    currency: "Valuta",
    gross: "Bruto",
    fee: "Kosten",
    net: "Netto",
    id: "Transactiereferentie",
    name: "Naam",
    account: "Bankrekening",
    payments: &[
        "Vooraf goedgekeurde betaling \u{2013} rekening betaald door gebruiker",
        "Express Checkout-betaling",
        "Kosten",
        "Bankstorting naar PP-rekening",
        "Algemene kaartstorting",
        "Bankstorting",
        "General Withdrawal",
        "Transfer to bank",
    ],
    conversions: &["Algemene valutaomrekening"],
    holds: &[
        "Hold",
        "Authorization",
        "Reserve",
        "Reversal of General Account Hold",
    ],
};

const LANGUAGES: [&Language; 1] = [&DUTCH];

/// Where the columns of a language stand in one file.
struct Columns<'a> {
    language: &'a Language,
    headers: Vec<&'a str>,
}

impl Columns<'_> {
    /// What `row` holds under `header`, or nothing where the file has no
    /// such column or the cell is blank.
    fn told(&self, row: &Row, header: &str) -> Option<String> {
        let at = self.headers.iter().position(|known| *known == header)?;
        stated(row.cell(at))
    }

    /// The amount `row` holds under `header`, in the row's own currency.
    /// `None` when the cell is blank, and an error when it or the currency
    /// cannot be read.
    fn figure(&self, row: &Row, header: &str) -> Result<Option<Money>, ()> {
        let Some(written) = self.told(row, header) else {
            return Ok(None);
        };
        let named = self.told(row, self.language.currency).unwrap_or_default();
        let currency = Currency::new(&named).ok_or(())?;
        amount::grouped(&written, currency)
            .map(Some)
            .map_err(|_| ())
    }

    /// The gross amount of `row`, when it can be read.
    fn gross(&self, row: &Row) -> Option<Money> {
        self.figure(row, self.language.gross).ok().flatten()
    }
}

/// A row that takes part in the roll-up.
struct Line<'a> {
    row: &'a Row,
    conversion: bool,
    id: Option<String>,
    reference: Option<String>,
}

/// The rows of a file and what they roll up into.
struct Rollup<'a> {
    columns: Columns<'a>,
    lines: Vec<Line<'a>>,
    unreadable: Vec<usize>,
    /// The lines of the payments whose conversion rows decide nothing.
    unsettled: Vec<usize>,
}

impl Rollup<'_> {
    /// The payment a conversion row belongs to, by its reference: a
    /// payment of the file other than the row itself.
    fn parent<'l>(&self, line: &'l Line<'_>) -> Option<&'l str> {
        let reference = line.reference.as_deref().filter(|_| line.conversion)?;
        let payment =
            |other: &&Line<'_>| !other.conversion && other.id.as_deref() == Some(reference);
        let named = self.lines.iter().any(|other| payment(&other));
        (named && line.id.as_deref() != Some(reference)).then_some(reference)
    }

    /// Whether `line` is one of several payments under one reference that
    /// conversion rows name. Nothing in the file then says which of them
    /// was converted.
    fn contested(&self, line: &Line<'_>) -> bool {
        let Some(id) = line.id.as_deref().filter(|_| !line.conversion) else {
            return false;
        };
        let same = |other: &&Line<'_>| !other.conversion && other.id.as_deref() == Some(id);
        let converted = self
            .lines
            .iter()
            .any(|other| self.parent(other) == Some(id));
        converted && self.lines.iter().filter(same).count() > 1
    }

    /// The conversion rows of the payment at `index`. Of several payments
    /// under one reference the first carries them, so that they are not
    /// entries of their own, and none of those payments is settled by them.
    fn conversions(&self, index: usize, line: &Line<'_>) -> Vec<&Line<'_>> {
        let Some(id) = line.id.as_deref().filter(|_| !line.conversion) else {
            return Vec::new();
        };
        let same = |other: &Line<'_>| !other.conversion && other.id.as_deref() == Some(id);
        if self.lines.iter().position(same) != Some(index) {
            return Vec::new();
        }
        self.lines
            .iter()
            .filter(|other| self.parent(other) == Some(id))
            .collect()
    }

    /// The currency the wallet holds, as one payment's conversion shows
    /// it: one leg restates the payment in its own currency, and the rest
    /// are in one other currency, which is the wallet's.
    fn wallet(native: Currency, legs: &[Money]) -> Option<Currency> {
        let restated = legs.iter().any(|leg| leg.currency() == native);
        let mut others = legs.iter().map(|leg| leg.currency());
        let mut others = others.by_ref().filter(|other| *other != native);
        let first = others.next().filter(|_| restated)?;
        others.all(|other| other == first).then_some(first)
    }

    /// The wallet's currency as the whole file shows it, or `None` when
    /// no payment was converted or two of them disagree.
    fn file_wallet(&self) -> Option<Currency> {
        let mut seen = self.lines.iter().enumerate().filter_map(|(index, line)| {
            let native = self.columns.gross(line.row)?.currency();
            let legs = self.conversions(index, line);
            let legs: Vec<Money> = legs
                .iter()
                .filter_map(|leg| self.columns.gross(leg.row))
                .collect();
            Self::wallet(native, &legs)
        });
        let first = seen.next()?;
        seen.all(|other| other == first).then_some(first)
    }

    /// The fee of a payment: what the net amount is short of the gross,
    /// or else the fee column. An error when neither can be read.
    fn fee(&self, row: &Row, gross: Money) -> Result<Option<Money>, ()> {
        let language = self.columns.language;
        if let Ok(Some(net)) = self.columns.figure(row, language.net) {
            return net
                .minor()
                .checked_sub(gross.minor())
                .and_then(|minor| Money::new(minor, gross.currency()))
                .map(Some)
                .ok_or(());
        }
        self.columns.figure(row, language.fee)
    }

    /// The entries of the payment at `index`: itself and its fee. `None`
    /// when its day, its amount or its fee cannot be read.
    fn entries(&mut self, index: usize, wallet: Option<Currency>) -> Option<Vec<Entry>> {
        let line = self.lines.get(index)?;
        let language = self.columns.language;
        let told = |header: &str| self.columns.told(line.row, header);
        let booked: Date = date::slashed(&told(language.date)?).ok()?;
        let gross = self.columns.gross(line.row)?;
        let fee = self.fee(line.row, gross).ok()?;

        let native = gross.currency();
        let conversions = self.conversions(index, line);
        let read = conversions
            .iter()
            .map(|leg| (leg.row.line(), self.columns.gross(leg.row)));
        let (legs, lost): (Vec<_>, Vec<_>) = read.partition(|(_, leg)| leg.is_some());
        let legs: Vec<Money> = legs.into_iter().filter_map(|(_, leg)| leg).collect();
        let lost: Vec<usize> = lost.into_iter().map(|(line, _)| line).collect();
        // The payment's own conversion says most, and the rest of the file
        // speaks where it does not. Where neither does, nothing is assumed.
        let wallet = Self::wallet(native, &legs).or(wallet);
        let (home, away): (Vec<Money>, Vec<Money>) =
            legs.iter().partition(|leg| Some(leg.currency()) == wallet);
        // Only a single leg says what one payment came to.
        let single = |legs: &[Money]| match legs {
            [one] => Some(one.directed(gross.minor() < 0)),
            _ => None,
        };

        let contested = self.contested(line);
        let mut entry = Entry::new(booked, gross);
        if contested {
            // Which of the payments under this reference the conversion
            // belongs to is not in the file.
        } else if wallet == Some(native) {
            // The row is the wallet's side of the payment, and the
            // conversion says what it was for.
            if let Some(paid) = single(&away) {
                entry.settled = Some(gross);
                entry.amount = paid;
            }
        } else if away.iter().all(|leg| leg.currency() == native) {
            // Beside the leg in the wallet's currency there is at most the
            // one that restates the payment. A leg in a third currency
            // would make this a conversion of something else as well.
            entry.settled = single(&home);
        }
        let converted = contested || !legs.is_empty();
        let unsettled = (converted && entry.settled.is_none()).then_some(line.row.line());
        entry.kind = told(language.event);
        entry.bank_reference.clone_from(&line.id);
        entry.counterparty = Counterparty {
            name: told(language.name),
            account: told(language.account),
            bic: None,
        }
        .or_none();
        for (header, cell) in self.columns.headers.iter().zip(line.row.cells()) {
            entry.note(header, cell);
        }
        let ids = conversions.iter().filter_map(|leg| leg.id.as_deref());
        entry.note("conversion_ids", &ids.collect::<Vec<_>>().join(" "));

        let charged = fee.filter(|fee| fee.minor() != 0).map(|fee| {
            let mut charged = Entry::new(booked, fee);
            charged.kind = Some(language.fee.to_owned());
            charged.bank_reference.clone_from(&entry.bank_reference);
            charged.counterparty.clone_from(&entry.counterparty);
            charged
        });
        self.unreadable.extend(lost);
        self.unsettled.extend(unsettled);
        Some(std::iter::once(entry).chain(charged).collect())
    }

    /// The statement the rows roll up into, after `held` rows were set
    /// aside as holds.
    fn statement(mut self, held: usize) -> Statement {
        let mut statement = Statement::default();
        let wallet = self.file_wallet();
        let mut orphans = 0_usize;
        // Every row that is not folded into a payment: where it stands,
        // whether it is a conversion, and its line.
        let rows = self.lines.iter().enumerate();
        let own = rows.filter(|(_, line)| self.parent(line).is_none());
        let own: Vec<_> = own
            .map(|(index, line)| (index, line.conversion, line.row.line()))
            .collect();
        for (index, conversion, at) in own {
            match self.entries(index, wallet) {
                Some(entries) => {
                    // One for each row, fewer than the file's bytes.
                    orphans = orphans.saturating_add(usize::from(conversion));
                    statement.entries.extend(entries);
                }
                None => self.unreadable.push(at),
            }
        }
        self.unreadable.sort_unstable();
        let remarks = [
            (held > 0).then_some(Remark::NotBooked { count: held }),
            (orphans > 0).then_some(Remark::Orphaned { count: orphans }),
            (!self.unsettled.is_empty()).then_some(Remark::Unsettled {
                lines: self.unsettled,
            }),
            (!self.unreadable.is_empty()).then_some(Remark::Unreadable {
                lines: self.unreadable,
            }),
        ];
        statement.remarks.extend(remarks.into_iter().flatten());
        statement
    }
}

/// The language whose export has `headers` as its header row.
fn language(headers: &[&str]) -> Option<&'static Language> {
    let written =
        |language: &&&Language| language.signature.iter().all(|name| headers.contains(name));
    LANGUAGES.iter().find(written).copied()
}

/// Whether `header` is the header row of an export in a language this
/// crate has a profile for.
pub(crate) fn speaks(header: &Row) -> bool {
    let headers: Vec<&str> = header.cells().iter().map(|cell| cell.trim()).collect();
    language(&headers).is_some()
}

/// Reads a PayPal activity export into one statement.
///
/// # Errors
///
/// [`Error::NotThisFormat`] when the header is not PayPal's,
/// [`Error::UnsupportedLanguage`] when it is PayPal's in a language this
/// crate has no profile for, [`Error::UnknownEvent`] for a row of an event
/// the profile does not know, [`Error::RaggedRow`] for a row that is not as
/// wide as the header, [`Error::NotText`] for UTF-16 with half of a
/// surrogate pair or of a code unit in it, and an error of a limit when the
/// file passes one.
pub fn read(bytes: &[u8], options: &Options) -> Result<Vec<Statement>, Error> {
    options.limits.admit(bytes)?;
    let text = decode(bytes)?;
    let rows = rows(&text, Delimiter::Comma, &options.limits)?;
    let mut rows = rows.iter().filter(|row| !row.is_blank());
    let header = rows.next().ok_or(Error::NotThisFormat)?;
    // PayPal pads some headers with a space, and not the same ones in
    // every export.
    let headers: Vec<&str> = header.cells().iter().map(|cell| cell.trim()).collect();
    let Some(language) = language(&headers) else {
        let paypal = headers.contains(&REFERENCE);
        return Err(if paypal {
            Error::UnsupportedLanguage
        } else {
            Error::NotThisFormat
        });
    };
    let mut rollup = Rollup {
        columns: Columns { language, headers },
        lines: Vec::new(),
        unreadable: Vec::new(),
        unsettled: Vec::new(),
    };
    let mut held = 0_usize;
    for (count, row) in rows.enumerate() {
        // Fewer rows than bytes, so one more is never past `usize`.
        options.limits.admit_entries(count.saturating_add(1))?;
        if row.cells().len() != header.cells().len() {
            return Err(Error::RaggedRow { line: row.line() });
        }
        let Some(event) = rollup.columns.told(row, language.event) else {
            continue;
        };
        if language.holds.contains(&event.as_str()) {
            held = held.saturating_add(1);
            continue;
        }
        let conversion = language.conversions.contains(&event.as_str());
        if !conversion && !language.payments.contains(&event.as_str()) {
            return Err(Error::UnknownEvent { line: row.line() });
        }
        let id = rollup.columns.told(row, language.id);
        let reference = rollup.columns.told(row, REFERENCE);
        rollup.lines.push(Line {
            row,
            conversion,
            id,
            reference,
        });
    }
    Ok(vec![rollup.statement(held)])
}

#[cfg(test)]
mod tests;

//! Reading MT940, the SWIFT customer statement message.
//!
//! A file is a run of tagged fields. `:20:` opens a statement, `:25:` names
//! its account, `:60F:` states the opening balance and its currency, each
//! `:61:` is an entry with its narrative in the `:86:` that follows, and
//! `:62F:` closes the statement on its final balance. A statement too long
//! for one message continues on the next: that page repeats `:20:` and
//! `:25:`, reopens on `:60M:` and the page before it ends on `:62M:`.
//!
//! # The dialect of Dutch banks
//!
//! - The customer's reference in `:61:` carries the whole SEPA end-to-end
//!   reference, up to thirty-four characters where SWIFT allows sixteen.
//! - `:86:` is structured the German way, with a business transaction code
//!   and `?NN` subfields, and SEPA keywords inside the purpose, or with
//!   code words between slashes, in the two layouts `coded` describes with
//!   the banks' own documents.
//! - A message ends on a lone `-`, with or without the SWIFT envelope
//!   around it.
//!
//! # What an entry's `raw` holds
//!
//! `status` (`C`, `D`, `RC`, `RD`), `customer_reference`, `supplementary`,
//! `narrative` (field 86 as written), `gvc` (its business transaction
//! code), and each SEPA keyword the purpose carries (`EREF`, `MREF`,
//! `CRED`, `SVWZ`, `KREF`, `PURP`, `IBAN`, `BIC`, `ABWA`, `MDAT`, `COAM`,
//! `OAMT`) under its own name. A field 86 with code words between slashes
//! has each of them under its own name instead, with its value as the
//! field writes it (`CNTP` with all four subfields, `REMI` with its code
//! and issuer), and `BIC`.

mod coded;
mod lexer;
mod line;
mod narrative;

use crate::amount;
use crate::date;
use crate::error::Error;
use crate::limit::Options;
use crate::model::{Account, Balance, Counterparty, Entry, Period, Remark, Statement};
use crate::money::Currency;
use crate::text::{decode, reference, stated};

use lexer::Field;
use line::{Line, Refusal};
use narrative::Narrative;

/// A balance field: `C260401EUR1000,00` is a credit balance on 1 April
/// 2026 of a thousand euros.
fn balance(content: &str, around: i16) -> Option<Balance> {
    let content = content.trim();
    let (sign, rest) = content.split_at_checked(1)?;
    let (day, rest) = rest.split_at_checked(6)?;
    let (currency, magnitude) = rest.split_at_checked(3)?;
    let debit = match sign {
        "C" => false,
        "D" => true,
        _ => return None,
    };
    let currency = Some(currency).filter(|code| code.bytes().all(|byte| byte.is_ascii_uppercase()));
    let amount = amount::swift(magnitude, Currency::new(currency?)?).ok()?;
    let signed = if debit { amount.negated() } else { amount };
    Some(Balance {
        amount: signed,
        date: date::swift(day, around).ok()?,
    })
}

/// The statement being read, and what its fields have said so far.
#[derive(Default)]
struct Open {
    statement: Statement,
    /// The currency in force for the entries, from the last opening
    /// balance that could be read.
    currency: Option<Currency>,
    /// Whether the final balance has closed the statement.
    closed: bool,
    /// Whether the last closing balance field could not be read.
    closing_unreadable: bool,
}

impl Open {
    fn finished(mut self) -> Statement {
        if self.closing_unreadable {
            self.statement.remarks.push(Remark::ClosingUnreadable);
        }
        if let (Some(opening), Some(closing)) = (self.statement.opening, self.statement.closing) {
            self.statement.period = Some(Period {
                from: opening.date,
                to: closing.date,
            });
        }
        self.statement
    }
}

struct Reading<'o> {
    options: &'o Options,
    done: Vec<Statement>,
    open: Option<Open>,
    /// The last `:20:`, for a statement that starts without one of its own.
    id: Option<String>,
    /// An entry line waiting for the narrative that may follow it.
    pending: Option<Line>,
    entries: usize,
}

impl Reading<'_> {
    fn close(&mut self) {
        self.done.extend(self.open.take().map(Open::finished));
    }

    /// Opens a statement, closing the one before it.
    fn begin(&mut self) -> &mut Open {
        self.close();
        let statement = Statement {
            id: self.id.clone(),
            ..Statement::default()
        };
        self.open.insert(Open {
            statement,
            ..Open::default()
        })
    }

    /// The statement a field belongs to: the open one, or a new one when
    /// none is open or the last was closed by its final balance.
    fn current(&mut self) -> &mut Open {
        match self.open.take_if(|open| !open.closed) {
            Some(open) => self.open.insert(open),
            None => self.begin(),
        }
    }

    /// `:20:` opens a statement after the one before it has closed. On its
    /// own it only says the statement continues on another page.
    fn identify(&mut self, content: &str) {
        self.id = stated(content);
        if self.open.as_ref().is_none_or(|open| open.closed) {
            self.begin();
        }
    }

    /// `:25:` names the account. A page of the same statement repeats it,
    /// and another account is another statement, closed or not: its
    /// entries are never filed under the account before it.
    fn name_account(&mut self, content: &str) {
        let number = content.trim();
        let known = self.current().statement.account.as_ref();
        let another = known.is_some_and(|account| account.number != number);
        let open = if another {
            self.begin()
        } else {
            self.current()
        };
        open.statement.account = Some(Account {
            number: number.to_owned(),
            currency: None,
        });
    }

    /// `:60F:` opens a statement and `:60M:` reopens it on its next page,
    /// so only the first ends the currency in force. Keeping it across a
    /// `:60F:` that cannot be read would read a yen statement at the scale
    /// of the euro one above it.
    fn open_on(&mut self, content: &str, first_page: bool) {
        let read = balance(content, self.options.year);
        let open = self.current();
        match read {
            Some(balance) => {
                open.currency = Some(balance.amount.currency());
                open.statement.opening.get_or_insert(balance);
            }
            None if first_page => open.currency = None,
            None => {}
        }
    }

    /// `:62M:` hands a statement to its next page and `:62F:` ends it. The
    /// balance is assigned, never kept from the page before: a final
    /// balance that cannot be read must not leave an intermediate figure
    /// standing as the statement's own.
    fn close_on(&mut self, content: &str, last_page: bool) {
        let read = balance(content, self.options.year);
        let open = self.current();
        open.statement.closing = read;
        open.closing_unreadable = read.is_none();
        open.closed = last_page;
    }

    /// `:61:` is an entry of the open statement, which by now has named
    /// its account and its currency. One that comes after the final balance
    /// belongs to a statement that never opened.
    fn enter(&mut self, field: &Field) -> Result<(), Error> {
        let (line, options) = (field.line, self.options);
        // Counts of entries stop at the limit, far below `usize`.
        self.entries = self.entries.saturating_add(1);
        options.limits.admit_entries(self.entries)?;
        let open = self.current();
        if open.statement.account.is_none() {
            return Err(Error::NoAccount { line });
        }
        let currency = open.currency.ok_or(Error::NoCurrency { line })?;
        let parsed = line::parse(&field.content, currency, options.year);
        self.pending = Some(parsed.map_err(|refusal| match refusal {
            Refusal::Shape => Error::Malformed { line },
            Refusal::Value(flaw) => flaw.at(line),
        })?);
        Ok(())
    }

    /// Files the waiting entry, with the narrative that followed it or
    /// without one.
    fn file(&mut self, narrative: Option<&str>) {
        let (Some(line), Some(open)) = (self.pending.take(), &mut self.open) else {
            return;
        };
        let told = narrative.map(narrative::parse).unwrap_or_default();
        open.statement.entries.push(entry(line, &told, narrative));
    }

    fn read(&mut self, field: &Field) -> Result<(), Error> {
        if field.tag == "86" {
            self.file(Some(&field.content));
            return Ok(());
        }
        // Any other field ends the entry before it: a narrative further on
        // belongs to something else.
        self.file(None);
        match field.tag.as_str() {
            "20" => self.identify(&field.content),
            "25" => self.name_account(&field.content),
            "28C" => {
                let sequence = stated(&field.content);
                let known = &mut self.current().statement.sequence;
                *known = known.take().or(sequence);
            }
            "60F" => self.open_on(&field.content, true),
            "60M" => self.open_on(&field.content, false),
            "62M" => self.close_on(&field.content, false),
            "62F" => self.close_on(&field.content, true),
            "61" => self.enter(field)?,
            // Banks add fields of their own, and a file is not refused for
            // one this reader has no use for.
            _ => {}
        }
        Ok(())
    }
}

/// The entry a statement line and its narrative make.
fn entry(line: Line, told: &Narrative, narrative: Option<&str>) -> Entry {
    // SWIFT writes the value date first and the entry date second, and an
    // entry belongs to the day the bank booked it. Where the line states
    // no entry date, the two are one.
    let mut entry = Entry::new(line.entry.unwrap_or(line.value), line.amount);
    entry.value_date = Some(line.value);
    entry.counterparty = Counterparty {
        name: told.name.clone(),
        account: told.account.clone(),
        bic: told.keyword("BIC").map(str::to_owned),
    }
    .or_none();
    entry.remittance.clone_from(&told.description);
    let customer = line.customer.as_deref().filter(|_| !told.coded);
    entry.end_to_end_id = reference(told.keyword("EREF")).or_else(|| reference(customer));
    entry.bank_reference = line.bank;
    entry.kind = line.kind;
    entry.note("status", line.status);
    entry.note(
        "customer_reference",
        line.customer.as_deref().unwrap_or_default(),
    );
    entry.note(
        "supplementary",
        line.supplementary.as_deref().unwrap_or_default(),
    );
    entry.note("narrative", narrative.unwrap_or_default());
    entry.note("gvc", told.code.as_deref().unwrap_or_default());
    for (keyword, value) in &told.keywords {
        entry.note(keyword, value);
    }
    entry
}

/// Reads an MT940 file into its statements, in the order of the file.
///
/// A file holds one statement per account and day in a bulk delivery, and
/// each is returned with its own account, balances and entries.
///
/// # Errors
///
/// [`Error::NotThisFormat`] when the file has no `:20:` field,
/// [`Error::NotText`] for UTF-16 with half of a surrogate pair or of a
/// code unit in it, an error of a limit when it passes one, and the error
/// of the line that could not be read otherwise.
pub fn read(bytes: &[u8], options: &Options) -> Result<Vec<Statement>, Error> {
    options.limits.admit(bytes)?;
    let text = decode(bytes)?;
    let fields = lexer::fields(&text, &options.limits)?;
    if !fields.iter().any(|field| field.tag == "20") {
        return Err(Error::NotThisFormat);
    }
    let mut reading = Reading {
        options,
        done: Vec::new(),
        open: None,
        id: None,
        pending: None,
        entries: 0,
    };
    for field in &fields {
        reading.read(field)?;
    }
    reading.file(None);
    reading.close();
    Ok(reading.done)
}

#[cfg(test)]
mod tests;

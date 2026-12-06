//! Reading the ISO 20022 cash management messages: CAMT.053, the statement
//! of a day, CAMT.052, the report during it, and CAMT.054, the notification
//! of single bookings.
//!
//! The three differ in what they are for and hardly in how they are
//! written: each holds a group header and then statements (`Stmt`), reports
//! (`Rpt`) or notifications (`Ntfctn`) of an account, with its balances and
//! its entries. One reader takes all three and every version of them, and
//! answers one [`Statement`] per `Stmt`, `Rpt` or `Ntfctn`.
//!
//! The document is read as a stream and never as a whole tree. A document
//! type is refused and no entity a document declares is resolved, so a
//! file cannot expand into more than it is and cannot name anything
//! outside itself. The text has to be UTF-8, which is what banks write.
//!
//! # What is read
//!
//! - The opening balance is the first `OPBD` or `PRCD` balance and the
//!   closing balance the first `CLBD`.
//! - An entry whose status is `PDNG` or `INFO` is not on the account yet.
//!   It is left out and counted in [`Remark::NotBooked`].
//! - An entry is booked on its `BookgDt`, or on its `ValDt` where it has
//!   no booking date.
//! - A batch, an entry with two or more `TxDtls`, becomes one entry per
//!   transaction where the transactions add up to the entry's amount, and
//!   one entry for the whole where they do not or do not say.
//! - A split transaction's `amount` is the instructed amount where the
//!   file states one, and `settled` then holds what the account moved by.
//!
//! # What an entry's `raw` holds
//!
//! `message_id`, `status`, `entry_reference` (`NtryRef`), `reversal`
//! (`RvslInd`), `proprietary_code`, `additional_entry_info`,
//! `batch_message_id`, `batch_payment_id`, `transactions` (how many a
//! batch that was booked whole lists), and from the transaction details
//! `instruction_id`, `transaction_id`, `mandate_id`,
//! `payment_information_id`, `structured_reference`,
//! `additional_remittance_info` and `additional_transaction_info`.

mod entry;
mod tree;

use crate::ceiling::Options;
use crate::error::Error;
use crate::model::{Account, Balance, Period, Remark, Statement};
use crate::money::Currency;
use crate::text::without_bom;

use entry::Context;
use lunarlight_xml::{Element, Event, Reader};
use tree::{Stated, held, reader, refused};

/// The element each kind of message is in, under `Document`.
const MESSAGES: [&str; 3] = ["BkToCstmrStmt", "BkToCstmrAcctRpt", "BkToCstmrDbtCdtNtfctn"];

/// The element that holds one account's statement, report or notification.
const STATEMENTS: [&str; 3] = ["Stmt", "Rpt", "Ntfctn"];

/// The codes of a balance that opens a statement: the opening booked
/// balance, and the closing balance of the statement before.
const OPENING: [&str; 2] = ["OPBD", "PRCD"];

/// The code of the closing booked balance.
const CLOSING: &str = "CLBD";

/// One statement being put together.
struct Open {
    statement: Statement,
    not_booked: usize,
}

/// A document being read into its statements.
struct Reading<'a> {
    options: &'a Options,
    text: &'a str,
    message: Option<String>,
    entries: usize,
    done: Vec<Statement>,
}

impl Reading<'_> {
    fn context(&self) -> Context<'_> {
        Context {
            text: self.text,
            message: self.message.as_deref(),
        }
    }

    /// The account a statement is of: its IBAN, or the other identifier
    /// an account without one has.
    fn account(&self, node: &Element<'_>) -> Result<Option<Account>, Error> {
        let number = node
            .stated(&["Id", "IBAN"])
            .or_else(|| node.stated(&["Id", "Othr", "Id"]));
        let currency = match node.child("Ccy") {
            None => None,
            Some(stated) => {
                let line = self.context().line(stated);
                let code = stated.own_text();
                Some(Currency::new(code.trim()).ok_or(Error::BadCurrency { line })?)
            }
        };
        Ok(number.map(|number| Account { number, currency }))
    }

    /// A `Bal` element: its code and the balance it states.
    fn balance(&self, node: &Element<'_>) -> Result<(Option<String>, Balance), Error> {
        let context = self.context();
        let line = context.line(node);
        let amount = node.child("Amt").ok_or(Error::Malformed { line })?;
        let indicator = node
            .child("CdtDbtInd")
            .ok_or(Error::BadDirection { line })?;
        let amount = context.money(amount)?.directed(context.debit(indicator)?);
        let date = context
            .day(node.child("Dt"))?
            .ok_or(Error::NoDate { line })?;
        Ok((
            node.stated(&["Tp", "CdOrPrtry", "Cd"]),
            Balance { amount, date },
        ))
    }

    /// The period a statement says it covers.
    fn period(&self, node: &Element<'_>) -> Result<Option<Period>, Error> {
        let line = self.context().line(node);
        let day = |name: &str| match node.stated(&[name]) {
            None => Ok(None),
            Some(written) => crate::date::iso(&written)
                .map(Some)
                .map_err(|flaw| flaw.at(line)),
        };
        let from = day("FrDtTm")?;
        let to = day("ToDtTm")?;
        Ok(from.zip(to).map(|(from, to)| Period { from, to }))
    }

    /// The rest of the element `node` opened, read into a tree, with no
    /// element in it holding more text than the field ceiling.
    fn tree<'t>(&self, source: &mut Reader<'t>, node: Element<'t>) -> Result<Element<'t>, Error> {
        let tree = source.complete(node).map_err(refused)?;
        held(&tree, self.text, self.options.ceilings.field)?;
        Ok(tree)
    }

    /// Adds to `open` what one element directly inside a statement says.
    fn state(&mut self, open: &mut Open, node: &Element<'_>) -> Result<(), Error> {
        let statement = &mut open.statement;
        match node.local() {
            "Id" => statement.id = crate::text::stated(&node.own_text()),
            // The electronic sequence number is the one a bank counts
            // without gaps. The legal one is the number on paper.
            "ElctrncSeqNb" => statement.sequence = crate::text::stated(&node.own_text()),
            "LglSeqNb" => {
                statement.sequence = statement
                    .sequence
                    .take()
                    .or(crate::text::stated(&node.own_text()));
            }
            "FrToDt" => statement.period = self.period(node)?,
            "Acct" => statement.account = self.account(node)?,
            "Bal" => {
                let (code, balance) = self.balance(node)?;
                let code = code.unwrap_or_default();
                if OPENING.contains(&code.as_str()) {
                    statement.opening = statement.opening.or(Some(balance));
                }
                if code == CLOSING {
                    statement.closing = statement.closing.or(Some(balance));
                }
            }
            "Ntry" => {
                // Counts of entries stop at the ceiling, far below `usize`.
                self.entries = self.entries.saturating_add(1);
                self.options.ceilings.admit_entries(self.entries)?;
                match entry::read(node, &self.context())? {
                    Some(entries) => statement.entries.extend(entries),
                    None => open.not_booked = open.not_booked.saturating_add(1),
                }
            }
            // A message carries more than a ledger needs, and a later
            // version may add to it.
            _ => {}
        }
        Ok(())
    }

    /// Reads the statement whose element just opened, to where it closes.
    fn statement(&mut self, source: &mut Reader<'_>) -> Result<(), Error> {
        let mut open = Open {
            statement: Statement::default(),
            not_booked: 0,
        };
        loop {
            match source.read().map_err(refused)? {
                Event::Start(node) => {
                    let node = self.tree(source, node)?;
                    self.state(&mut open, &node)?;
                }
                // The document cannot end inside the statement, so this is
                // the statement closing.
                Event::End(_) | Event::Eof => break,
                _ => {}
            }
        }
        if open.not_booked > 0 {
            open.statement.remarks.push(Remark::NotBooked {
                count: open.not_booked,
            });
        }
        self.done.push(open.statement);
        Ok(())
    }
}

/// Reads a CAMT.052, CAMT.053 or CAMT.054 document into its statements,
/// in the order of the file.
///
/// # Errors
///
/// [`Error::NotText`] when the bytes are not UTF-8, [`Error::NotThisFormat`]
/// when they are not XML or the document is not one of the three messages,
/// [`Error::Dtd`] and [`Error::Entity`] for a document type and for a
/// reference to anything one would declare, an error of a ceiling when the
/// file passes one, and otherwise the error of the element that could not
/// be read, with its line.
pub fn read(bytes: &[u8], options: &Options) -> Result<Vec<Statement>, Error> {
    options.ceilings.admit(bytes)?;
    let text = without_bom(std::str::from_utf8(bytes).map_err(|_| Error::NotText)?);
    if !text.trim_start().starts_with('<') {
        return Err(Error::NotThisFormat);
    }
    let mut source = reader(text, &options.ceilings);
    let mut reading = Reading {
        options,
        text,
        message: None,
        entries: 0,
        done: Vec::new(),
    };
    // How many of `Document` and its message element are open.
    let mut depth = 0usize;
    let mut found = false;
    loop {
        match source.read().map_err(refused)? {
            Event::Start(node) => match (depth, node.local()) {
                (0, "Document") => depth = 1,
                (1, name) if MESSAGES.contains(&name) => {
                    depth = 2;
                    found = true;
                }
                (0 | 1, _) => return Err(Error::NotThisFormat),
                (_, name) if STATEMENTS.contains(&name) => reading.statement(&mut source)?,
                _ => {
                    let header = reading.tree(&mut source, node)?;
                    reading.message = reading.message.take().or(header.stated(&["MsgId"]));
                }
            },
            Event::End(_) => depth = depth.saturating_sub(1),
            Event::Eof => break,
            _ => {}
        }
    }
    if found {
        Ok(reading.done)
    } else {
        Err(Error::NotThisFormat)
    }
}

#[cfg(test)]
mod tests;

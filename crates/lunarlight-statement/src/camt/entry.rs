//! Turning one `Ntry` element into the entries it books.
//!
//! An entry is usually one movement. A batch is one booking of many
//! transactions: the bank books the total and lists what it is made of.
//! Where the list adds up to the total each transaction becomes an entry of
//! its own, because that is what a ledger matches against. Where it does
//! not, the total is booked once and whole, since the account moved by the
//! total whatever the list says.

use jiff::civil::Date;

use lunarlight_xml::Element;

use super::tree::Stated;
use crate::amount;
use crate::date;
use crate::error::Error;
use crate::model::{Counterparty, Direction, Entry};
use crate::money::{Currency, Money};
use crate::text::{collapse, line_of, reference, stated};

/// The statuses of an entry that is not on the account yet: pending, and
/// for information only.
const NOT_BOOKED: [&str; 2] = ["PDNG", "INFO"];

/// What every entry of one message shares.
pub(crate) struct Context<'a> {
    /// The document, for the line an element stands on.
    pub text: &'a str,
    /// The message's own identifier, from its group header.
    pub message: Option<&'a str>,
}

impl Context<'_> {
    /// The line `node` opens on.
    pub(crate) fn line(&self, node: &Element<'_>) -> usize {
        line_of(self.text, node.start_tag().start)
    }

    /// The amount an `Amt` element states, unsigned: its text in the
    /// currency of its `Ccy` attribute.
    pub(crate) fn money(&self, amount: &Element<'_>) -> Result<Money, Error> {
        let line = self.line(amount);
        let named = amount.currency().and_then(Currency::new);
        let currency = named.ok_or(Error::BadCurrency { line })?;
        amount::xml(&amount.own_text(), currency).map_err(|flaw| flaw.at(line))
    }

    /// Whether a `CdtDbtInd` element says money left the account.
    pub(crate) fn debit(&self, indicator: &Element<'_>) -> Result<bool, Error> {
        match indicator.own_text().trim() {
            "CRDT" => Ok(false),
            "DBIT" => Ok(true),
            _ => Err(Error::BadDirection {
                line: self.line(indicator),
            }),
        }
    }

    /// The day a date element states, in its `Dt` or its `DtTm`.
    pub(crate) fn day(&self, holder: Option<&Element<'_>>) -> Result<Option<Date>, Error> {
        let Some(holder) = holder else {
            return Ok(None);
        };
        let Some(written) = holder.stated(&["Dt"]).or_else(|| holder.stated(&["DtTm"])) else {
            return Ok(None);
        };
        let read = date::iso(&written).map_err(|flaw| flaw.at(self.line(holder)))?;
        Ok(Some(read))
    }
}

/// The status of an entry: a bare code, or since version 8 of the message
/// a code inside a `Cd`.
fn status(entry: &Element<'_>) -> Option<String> {
    entry
        .stated(&["Sts", "Cd"])
        .or_else(|| entry.stated(&["Sts"]))
}

/// The bank transaction code as `DOMAIN/FAMILY/SUBFAMILY`, as far as the
/// file states it.
fn kind(entry: &Element<'_>) -> Option<String> {
    let code = entry.child("BkTxCd")?;
    let parts = [
        code.stated(&["Domn", "Cd"]),
        code.stated(&["Domn", "Fmly", "Cd"]),
        code.stated(&["Domn", "Fmly", "SubFmlyCd"]),
    ];
    let stated: Vec<String> = parts.into_iter().flatten().collect();
    (!stated.is_empty()).then(|| stated.join("/"))
}

/// A party of a transaction, by the role the message gives it.
fn party(detail: &Element<'_>, role: &str) -> Counterparty {
    let name = |role: &str| {
        let direct = detail.stated(&["RltdPties", role, "Nm"]);
        // Since version 8 the party sits one element deeper.
        direct.or_else(|| detail.stated(&["RltdPties", role, "Pty", "Nm"]))
    };
    let account = format!("{role}Acct");
    let agent = format!("{role}Agt");
    // An account is an IBAN or, for a card scheme or a domestic number,
    // some other identifier. Reading the IBAN alone leaves those without
    // an account.
    let iban = detail.stated(&["RltdPties", &account, "Id", "IBAN"]);
    let bic = detail.stated(&["RltdAgts", &agent, "FinInstnId", "BICFI"]);
    Counterparty {
        name: name(role).or_else(|| name(&format!("Ultmt{role}"))),
        account: iban.or_else(|| detail.stated(&["RltdPties", &account, "Id", "Othr", "Id"])),
        bic: bic.or_else(|| detail.stated(&["RltdAgts", &agent, "FinInstnId", "BIC"])),
    }
}

/// The other side of a transaction: the debtor of money that came in and
/// the creditor of money that went out, or the ultimate party of that role
/// where the direct one is not named.
///
/// The party of the other role is the holder of the account, or stands in
/// for the holder, so it is never taken: a transaction that names nobody
/// on the far side has no counterparty.
fn counterparty(detail: &Element<'_>, debit: bool) -> Option<Counterparty> {
    party(detail, if debit { "Cdtr" } else { "Dbtr" }).or_none()
}

/// Adds to `entry` what one `TxDtls` states about it.
fn describe(entry: &mut Entry, detail: &Element<'_>, debit: bool) {
    let told = |path: &[&str]| detail.stated(path).unwrap_or_default();
    entry.end_to_end_id = reference(detail.stated(&["Refs", "EndToEndId"]).as_deref());
    let servicer = detail.stated(&["Refs", "AcctSvcrRef"]);
    entry.bank_reference = entry.bank_reference.take().or(servicer);
    entry.counterparty = counterparty(detail, debit);
    let unstructured = detail
        .child("RmtInf")
        .into_iter()
        .flat_map(|remittance| remittance.children_named("Ustrd").map(Element::own_text));
    entry.remittance = stated(&collapse(&unstructured.collect::<Vec<_>>().join(" ")));
    entry.note("instruction_id", &told(&["Refs", "InstrId"]));
    entry.note("transaction_id", &told(&["Refs", "TxId"]));
    entry.note("mandate_id", &told(&["Refs", "MndtId"]));
    entry.note("payment_information_id", &told(&["Refs", "PmtInfId"]));
    entry.note(
        "structured_reference",
        &told(&["RmtInf", "Strd", "CdtrRefInf", "Ref"]),
    );
    entry.note(
        "additional_remittance_info",
        &told(&["RmtInf", "Strd", "AddtlRmtInf"]),
    );
    entry.note("additional_transaction_info", &told(&["AddtlTxInf"]));
}

/// One transaction of a batch: what the account moved by for it, and
/// which way.
struct Share<'a> {
    detail: &'a Element<'a>,
    booked: Money,
    debit: bool,
}

/// What each transaction of a batch moved the account by, or `None` when
/// one of them does not say, or says it in another currency than the
/// entry's.
fn shares<'a>(
    details: &[&'a Element<'a>],
    whole: Money,
    debit: bool,
    context: &Context<'_>,
) -> Result<Option<Vec<Share<'a>>>, Error> {
    let mut shares = Vec::new();
    for detail in details {
        let stated = detail
            .child("Amt")
            .or_else(|| detail.path(&["AmtDtls", "TxAmt", "Amt"]));
        let Some(stated) = stated else {
            return Ok(None);
        };
        let debit = match detail.child("CdtDbtInd") {
            Some(indicator) => context.debit(indicator)?,
            None => debit,
        };
        let booked = context.money(stated)?.directed(debit);
        if booked.currency() != whole.currency() {
            return Ok(None);
        }
        shares.push(Share {
            detail,
            booked,
            debit,
        });
    }
    Ok(Some(shares))
}

/// The entries of a batch whose transactions add up to its total.
fn split(base: &Entry, shares: &[Share<'_>], context: &Context<'_>) -> Result<Vec<Entry>, Error> {
    let mut entries = Vec::new();
    for share in shares {
        let mut entry = base.clone();
        entry.amount = share.booked;
        entry.direction = if share.debit {
            Direction::Debit
        } else {
            Direction::Credit
        };
        // The amount the payer instructed is what the transaction was for.
        // Where the file states it, what the account moved by is stated
        // beside it.
        if let Some(instructed) = share.detail.path(&["AmtDtls", "InstdAmt", "Amt"]) {
            entry.amount = context.money(instructed)?.directed(share.debit);
            entry.settled = Some(share.booked);
        }
        describe(&mut entry, share.detail, share.debit);
        entries.push(entry);
    }
    Ok(entries)
}

/// The entries one `Ntry` books, or `None` for an entry that is not on the
/// account yet.
///
/// # Errors
///
/// The error of the first amount, currency, direction or date that cannot
/// be read, [`Error::Malformed`] for an entry without an amount and
/// [`Error::NoDate`] for one without a day.
pub(crate) fn read(node: &Element<'_>, context: &Context<'_>) -> Result<Option<Vec<Entry>>, Error> {
    let status = status(node);
    if status
        .as_deref()
        .is_some_and(|status| NOT_BOOKED.contains(&status))
    {
        return Ok(None);
    }
    let line = context.line(node);
    let amount = node.child("Amt").ok_or(Error::Malformed { line })?;
    let indicator = node
        .child("CdtDbtInd")
        .ok_or(Error::BadDirection { line })?;
    let debit = context.debit(indicator)?;
    let whole = context.money(amount)?.directed(debit);
    let value = context.day(node.child("ValDt"))?;
    let booked = context.day(node.child("BookgDt"))?.or(value);

    let mut base = Entry::new(booked.ok_or(Error::NoDate { line })?, whole);
    base.direction = if debit {
        Direction::Debit
    } else {
        Direction::Credit
    };
    base.value_date = value;
    base.bank_reference = node.stated(&["AcctSvcrRef"]);
    base.kind = kind(node).or_else(|| node.stated(&["BkTxCd", "Prtry", "Cd"]));
    let told = |path: &[&str]| node.stated(path).unwrap_or_default();
    base.note("message_id", context.message.unwrap_or_default());
    base.note("status", status.as_deref().unwrap_or_default());
    base.note("entry_reference", &told(&["NtryRef"]));
    base.note("reversal", &told(&["RvslInd"]));
    base.note("proprietary_code", &told(&["BkTxCd", "Prtry", "Cd"]));
    base.note("additional_entry_info", &told(&["AddtlNtryInf"]));
    base.note("batch_message_id", &told(&["NtryDtls", "Btch", "MsgId"]));
    base.note("batch_payment_id", &told(&["NtryDtls", "Btch", "PmtInfId"]));

    let groups = node.children_named("NtryDtls");
    let details: Vec<&Element<'_>> = groups
        .flat_map(|group| group.children_named("TxDtls"))
        .collect();
    if let [only] = details.as_slice() {
        describe(&mut base, only, debit);
    }
    if details.len() < 2 {
        return Ok(Some(vec![base]));
    }
    let shares = shares(&details, whole, debit, context)?;
    let adds_up = shares.as_ref().is_some_and(|shares| {
        let sum: i128 = shares
            .iter()
            .map(|share| i128::from(share.booked.minor()))
            .sum();
        sum == i128::from(whole.minor())
    });
    match shares {
        Some(shares) if adds_up => split(&base, &shares, context).map(Some),
        _ => {
            base.note("transactions", &details.len().to_string());
            Ok(Some(vec![base]))
        }
    }
}

#[cfg(test)]
mod tests;

//! The profiles of the exports this crate knows.

use super::{Amounts, Delimiter, Denomination, Named, Positional};
use crate::money::Currency;

impl Named<'static> {
    /// A profile that names nothing yet: comma separated, a signed amount
    /// in euros with a period, and days as `2026-04-01`. A profile is this
    /// with the columns of its export filled in.
    pub const PLAIN: Self = Self {
        delimiter: Delimiter::Comma,
        signature: &[],
        date: "Date",
        date_pattern: "YYYY-MM-DD",
        value_date: None,
        amounts: Amounts::Signed("Amount"),
        decimal: '.',
        currency: Denomination::Fixed(Currency::EUR),
        fee: None,
        description: &[],
        name: None,
        account: None,
        own_account: None,
        reference: None,
        kind: None,
        state: None,
    };

    /// The export of ING in the Netherlands: one amount column and an
    /// `Af Bij` column that says which way it went.
    pub const ING_NL: Self = Self {
        signature: &["Datum", "Naam / Omschrijving", "Af Bij", "Bedrag (EUR)"],
        date: "Datum",
        date_pattern: "YYYYMMDD",
        amounts: Amounts::Indicated {
            amount: "Bedrag (EUR)",
            indicator: "Af Bij",
            debit: "Af",
            credit: Some("Bij"),
        },
        decimal: ',',
        description: &["Mededelingen"],
        name: Some("Naam / Omschrijving"),
        account: Some("Tegenrekening"),
        own_account: Some("Rekening"),
        ..Self::PLAIN
    };

    /// The export of N26.
    pub const N26: Self = Self {
        signature: &["Booking Date", "Partner Name", "Amount (EUR)"],
        date: "Booking Date",
        value_date: Some("Value Date"),
        amounts: Amounts::Signed("Amount (EUR)"),
        description: &["Payment Reference"],
        name: Some("Partner Name"),
        account: Some("Partner Iban"),
        ..Self::PLAIN
    };

    /// The export of Revolut: a row per movement in its own currency, with
    /// the fee beside it, and rows that were declined or are still pending
    /// among the completed ones.
    pub const REVOLUT: Self = Self {
        signature: &[
            "Type",
            "Started Date",
            "Completed Date",
            "Amount",
            "Currency",
            "State",
        ],
        date: "Completed Date",
        date_pattern: "YYYY-MM-DD ##:##:##",
        // Its signed `Amount` is the plain profile's.
        currency: Denomination::Column("Currency"),
        fee: Some("Fee"),
        name: Some("Description"),
        kind: Some("Type"),
        state: Some(("State", &["COMPLETED"])),
        ..Self::PLAIN
    };
}

impl Positional<'static> {
    /// The export of ASN Bank: nineteen or twenty cells a row, with or
    /// without a header row, and descriptions wrapped in apostrophes.
    pub const ASN: Self = Self {
        delimiter: Delimiter::Comma,
        header: &["Datum", "Je rekening"],
        widths: &[19, 20],
        date_pattern: "DD-MM-YYYY",
        booked: 0,
        value_date: Some(12),
        own_account: Some(1),
        account: Some(2),
        name: Some(3),
        currency: Some(9),
        fallback: Currency::EUR,
        amount: 10,
        decimal: '.',
        reference: Some(15),
        description: &[16, 17],
        wrapper: Some('\''),
    };
}

#[cfg(test)]
mod tests;

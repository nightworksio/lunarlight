use super::*;
use crate::ceiling::Options;
use crate::model::{Direction, Entry, Remark, Statement};

fn options() -> Options {
    Options::in_year(2026)
}

fn named(profile: &Named<'_>, text: &str) -> Vec<Statement> {
    profile.read(text.as_bytes(), &options()).unwrap()
}

fn told(entry: &Entry) -> (i64, Option<&str>, Option<&str>, Option<&str>) {
    let counterparty = entry.counterparty.as_ref();
    (
        entry.amount.minor(),
        counterparty.and_then(|other| other.name.as_deref()),
        counterparty.and_then(|other| other.account.as_deref()),
        entry.remittance.as_deref(),
    )
}

#[test]
fn the_ing_export_points_an_amount_with_af_and_bij() {
    let text = "\"Datum\",\"Naam / Omschrijving\",\"Rekening\",\"Tegenrekening\",\"Code\",\
                \"Af Bij\",\"Bedrag (EUR)\",\"Mutatiesoort\",\"Mededelingen\"\n\
                \"20260403\",\"Tuinvereniging De Spade\",\"NL45LUNA0000000001\",\
                \"NL18LUNA0000000002\",\"IC\",\"Af\",\"12,50\",\"Incasso\",\"Contributie april\"\n\
                \"20260425\",\"Bakkerij Het Zoete Broodje\",\"NL45LUNA0000000001\",\"\",\"OV\",\
                \"Bij\",\"2.150,00\",\"Overschrijving\",\"\"\n";
    let read = named(&Named::ING_NL, text);
    let account = read[0]
        .account
        .as_ref()
        .map(|account| account.number.as_str());
    assert_eq!(account, Some("NL45LUNA0000000001"));
    let first = &read[0].entries[0];
    let expected = (
        -1250,
        Some("Tuinvereniging De Spade"),
        Some("NL18LUNA0000000002"),
        Some("Contributie april"),
    );
    assert_eq!(told(first), expected);
    assert_eq!(first.booked.to_string(), "2026-04-03");
    assert_eq!(first.amount.currency(), Currency::EUR);
    let second = &read[0].entries[1];
    assert_eq!(
        told(second),
        (215_000, Some("Bakkerij Het Zoete Broodje"), None, None)
    );
    assert_eq!(second.direction, Direction::Credit);
}

#[test]
fn the_n26_export_signs_its_amount_and_states_a_value_date() {
    let text = "\"Booking Date\",\"Value Date\",\"Partner Name\",\"Partner Iban\",\"Type\",\
                \"Payment Reference\",\"Account Name\",\"Amount (EUR)\"\n\
                2026-04-03,2026-04-02,Fietsenwinkel Trapper,NL61LUNA0000000004,Debit Transfer,\
                Bestelling 7731,Main Account,-49.99\n";
    let read = named(&Named::N26, text);
    let entry = &read[0].entries[0];
    let expected = (
        -4999,
        Some("Fietsenwinkel Trapper"),
        Some("NL61LUNA0000000004"),
        Some("Bestelling 7731"),
    );
    assert_eq!(told(entry), expected);
    assert_eq!(
        entry.value_date.map(|day| day.to_string()).as_deref(),
        Some("2026-04-02")
    );
    assert_eq!(read[0].account, None);
}

#[test]
fn the_revolut_export_books_completed_rows_in_their_own_currency_with_their_fee() {
    let text = "Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State,Balance\n\
                CARD_PAYMENT,Current,2026-04-02 18:01:02,2026-04-03 04:05:06,Kiosk Het Station,-3.20,0.00,EUR,COMPLETED,96.80\n\
                EXCHANGE,Current,2026-04-04 10:00:00,2026-04-04 10:00:01,Exchanged to USD,-50.00,0.25,EUR,COMPLETED,46.55\n\
                CARD_PAYMENT,Current,2026-04-05 09:00:00,,Hotel De Zon,-80.00,0.00,EUR,PENDING,\n\
                TOPUP,Current,2026-04-06 09:00:00,2026-04-06 09:00:05,Top-Up,1200,0,JPY,COMPLETED,1200\n";
    let read = named(&Named::REVOLUT, text);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].remarks, [Remark::NotBooked { count: 1 }]);
    let entries = &read[0].entries;
    assert_eq!(entries.len(), 3);
    assert_eq!(
        told(&entries[0]),
        (-320, Some("Kiosk Het Station"), None, None)
    );
    assert_eq!(entries[0].booked.to_string(), "2026-04-03");
    assert_eq!(
        (entries[0].kind.as_deref(), entries[0].settled),
        (Some("CARD_PAYMENT"), None)
    );
    assert_eq!(entries[1].settled.map(Money::minor), Some(-5025));
    assert_eq!(
        entries[2].amount,
        Money::new(1200, Currency::new("JPY").unwrap()).unwrap()
    );
}

use crate::money::Money;

#[test]
fn each_profile_refuses_the_export_of_another() {
    let ing = "Datum,Naam / Omschrijving,Rekening,Tegenrekening,Af Bij,Bedrag (EUR),Mededelingen\n";
    let n26 = "Booking Date,Value Date,Partner Name,Partner Iban,Payment Reference,Amount (EUR)\n";
    let revolut = "Type,Started Date,Completed Date,Description,Amount,Fee,Currency,State\n";
    let read = |profile: &Named<'_>, text: &str| profile.read(text.as_bytes(), &options());
    assert_eq!(read(&Named::ING_NL, ing), Ok(Vec::new()));
    assert_eq!(read(&Named::N26, n26), Ok(Vec::new()));
    assert_eq!(read(&Named::REVOLUT, revolut), Ok(Vec::new()));
    for (profile, others) in [
        (Named::ING_NL, [n26, revolut]),
        (Named::N26, [ing, revolut]),
        (Named::REVOLUT, [ing, n26]),
    ] {
        for other in others {
            assert_eq!(read(&profile, other), Err(Error::NotThisFormat));
        }
    }
    assert_eq!(
        Positional::ASN.read(ing.as_bytes(), &options()),
        Err(Error::NotThisFormat)
    );
    assert_eq!(
        read(&Named::PLAIN, "Date,Amount\n2026-04-03,1.00\n").map(|read| read.len()),
        Ok(1)
    );
}

use crate::error::Error;

#[test]
fn the_asn_export_is_read_by_place_with_or_without_its_header() {
    let row = "03-04-2026,NL45LUNA0000000001,NL18LUNA0000000002,Tuinvereniging De Spade,,,,EUR,\
               1000.00,EUR,-12.50,03-04-2026,02-04-2026,1234,INC,57,'E2E-0001','Contributie april',4";
    let bare = Positional::ASN.read(row.as_bytes(), &options()).unwrap();
    let entry = &bare[0].entries[0];
    let expected = (
        -1250,
        Some("Tuinvereniging De Spade"),
        Some("NL18LUNA0000000002"),
        Some("E2E-0001 / Contributie april"),
    );
    assert_eq!(told(entry), expected);
    assert_eq!(entry.booked.to_string(), "2026-04-03");
    assert_eq!(
        entry.value_date.map(|day| day.to_string()).as_deref(),
        Some("2026-04-02")
    );
    assert_eq!(entry.bank_reference.as_deref(), Some("57"));
    assert_eq!(entry.amount.currency(), Currency::EUR);
    let account = bare[0]
        .account
        .as_ref()
        .map(|account| account.number.as_str());
    assert_eq!(account, Some("NL45LUNA0000000001"));
    let headed = format!("Datum,Je rekening,Tegenrekening\n{row},\n");
    let headed = Positional::ASN.read(headed.as_bytes(), &options()).unwrap();
    assert_eq!(told(&headed[0].entries[0]), expected);
}

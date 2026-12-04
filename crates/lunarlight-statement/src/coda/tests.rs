use super::*;
use crate::ceiling::Ceilings;
use crate::model::{Counterparty, Remark};

const IBAN: &str = "BE50999000000118";

/// A record of 128 characters with `fields` at their places, counted
/// from one, and blanks everywhere else.
fn record(fields: &[(usize, &str)]) -> String {
    let mut characters = vec![' '; WIDTH];
    for (from, text) in fields {
        for (offset, character) in text.chars().enumerate() {
            characters[from - 1 + offset] = character;
        }
    }
    characters.into_iter().collect()
}

fn header() -> String {
    record(&[
        (1, "0"),
        (2, "0000"),
        (6, "060426"),
        (12, "999"),
        (15, "05"),
        (25, "REF0000001"),
        (128, "2"),
    ])
}

fn old(sign: &str, amount: &str, day: &str) -> String {
    let (zone, sequence) = (format!("{IBAN:<34}EUR"), "042");
    record(&[
        (1, "1"),
        (2, "3"),
        (3, sequence),
        (6, &zone),
        (43, sign),
        (44, amount),
        (59, day),
    ])
}

fn new(sign: &str, amount: &str, day: &str) -> String {
    let zone = format!("{IBAN:<34}EUR");
    record(&[
        (1, "8"),
        (2, "042"),
        (5, &zone),
        (42, sign),
        (43, amount),
        (58, day),
    ])
}

fn movement(
    sequence: &str,
    detail: &str,
    sign: &str,
    amount: &str,
    more: &[(usize, &str)],
) -> String {
    let mut fields = vec![
        (1, "21"),
        (3, sequence),
        (7, detail),
        (11, "BANKREF00000000000001"),
        (32, sign),
        (33, amount),
        (48, "020426"),
        (54, "00150000"),
        (62, "0"),
        (116, "030426"),
        (122, "042"),
        (125, "0"),
    ];
    fields.extend_from_slice(more);
    record(&fields)
}

fn trailer() -> String {
    record(&[
        (1, "9"),
        (17, "000005"),
        (23, "000000000012500"),
        (38, "000000000250000"),
    ])
}

fn options() -> Options {
    Options::in_year(2026)
}

fn file(records: &[String]) -> String {
    records.join("\n") + "\n"
}

fn attempt(records: &[String]) -> Result<Vec<Statement>, Error> {
    read(file(records).as_bytes(), &options())
}

fn one(records: &[String]) -> Statement {
    let mut read = attempt(records).unwrap();
    assert_eq!(read.len(), 1);
    read.remove(0)
}

/// A statement of `movements` between a header, an old balance and a
/// trailer.
fn around(movements: &[String]) -> Vec<String> {
    let mut records = vec![header(), old("0", "000000001000000", "010426")];
    records.extend_from_slice(movements);
    records.push(trailer());
    records
}

fn euros(minor: i64) -> Money {
    Money::new(minor, Currency::EUR).unwrap()
}

fn ymd(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).unwrap()
}

fn raw(entry: &Entry) -> Vec<(&str, &str)> {
    entry
        .raw
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

#[test]
fn a_statement_states_its_account_balances_period_and_entries() {
    let statement = one(&[
        header(),
        old("0", "000000001000000", "010426"),
        movement("0001", "0000", "1", "000000000012500", &[]),
        movement("0002", "0000", "0", "000000000250000", &[]),
        new("0", "000000001237500", "050426"),
        trailer(),
    ]);
    let account = Account {
        number: IBAN.to_owned(),
        currency: Some(Currency::EUR),
    };
    assert_eq!(statement.account, Some(account));
    assert_eq!(statement.id.as_deref(), Some("REF0000001"));
    assert_eq!(statement.sequence.as_deref(), Some("042"));
    let opening = Balance {
        amount: euros(100_000),
        date: ymd(2026, 4, 1),
    };
    let closing = Balance {
        amount: euros(123_750),
        date: ymd(2026, 4, 5),
    };
    assert_eq!(
        (statement.opening, statement.closing),
        (Some(opening), Some(closing))
    );
    assert_eq!(
        statement.period,
        Some(Period {
            from: ymd(2026, 4, 1),
            to: ymd(2026, 4, 5)
        })
    );
    let moved: Vec<i64> = statement
        .entries
        .iter()
        .map(|entry| entry.amount.minor())
        .collect();
    assert_eq!(moved, [-1250, 25_000]);
    assert_eq!(statement.remarks, Vec::<Remark>::new());
    assert_eq!(statement.check(), Ok(crate::Verdict::Balanced));
}

#[test]
fn a_movement_states_its_days_its_code_and_its_numbers() {
    let statement = one(&around(&[movement(
        "0001",
        "0000",
        "1",
        "000000000012500",
        &[],
    )]));
    let entry = &statement.entries[0];
    assert_eq!(
        (entry.booked, entry.value_date),
        (ymd(2026, 4, 3), Some(ymd(2026, 4, 2)))
    );
    assert_eq!(
        (entry.amount, entry.direction),
        (euros(-1250), Direction::Debit)
    );
    assert_eq!(
        entry.bank_reference.as_deref(),
        Some("BANKREF00000000000001")
    );
    assert_eq!(entry.kind.as_deref(), Some("00150000"));
    assert_eq!(
        (entry.counterparty.as_ref(), entry.remittance.as_ref()),
        (None, None)
    );
    assert_eq!((entry.end_to_end_id.as_ref(), entry.settled), (None, None));
    let expected = [
        ("detail", "0000"),
        ("globalisation", "0"),
        ("sequence", "0001"),
        ("statement_sequence", "042"),
    ];
    assert_eq!(raw(entry), expected);
    assert_eq!((statement.closing, statement.period), (None, None));
}

#[test]
fn a_movement_without_an_entry_date_is_booked_on_its_value_date() {
    let valued = movement("0001", "0000", "0", "000000000000000", &[(116, "000000")]);
    let entry = one(&around(&[valued])).entries.remove(0);
    assert_eq!(
        (entry.booked, entry.value_date),
        (ymd(2026, 4, 2), Some(ymd(2026, 4, 2)))
    );
    assert_eq!(
        (entry.amount, entry.direction),
        (euros(0), Direction::Credit)
    );
    let booked = movement("0001", "0000", "1", "000000000000000", &[(48, "000000")]);
    let entry = one(&around(&[booked])).entries.remove(0);
    assert_eq!((entry.booked, entry.value_date), (ymd(2026, 4, 3), None));
    assert_eq!(entry.direction, Direction::Debit);
    let undated = movement(
        "0001",
        "0000",
        "0",
        "000000000000000",
        &[(48, "000000"), (116, "000000")],
    );
    assert_eq!(attempt(&around(&[undated])), Err(Error::NoDate { line: 3 }));
}

#[test]
fn the_second_and_third_part_of_a_movement_add_what_they_state() {
    // A communication runs on from one part into the next, so a word is
    // cut where the field ends.
    let first = format!("{:<50}apr", "Contributie");
    let iban = format!("{:<34}EUR", "BE23999000000229");
    let statement = one(&around(&[
        movement("0001", "0000", "1", "000000000012500", &[(63, &first)]),
        record(&[
            (1, "22"),
            (11, "il, tuinvereniging"),
            (64, "E2E-2026-0001"),
            (99, "LUNABEBB"),
            (113, "1"),
            (114, "MD06"),
            (118, "SUPP"),
            (122, "OTHR"),
        ]),
        record(&[
            (1, "23"),
            (11, &iban),
            (48, "Tuinvereniging De Spade"),
            (83, " lid 42"),
        ]),
        record(&[
            (1, "31"),
            (11, "BANKREF00000000000001"),
            (32, "00150000"),
            (40, "0"),
            (41, "Europese"),
        ]),
        record(&[(1, "32"), (11, " incasso,")]),
        record(&[(1, "33"), (11, " terugkerend")]),
    ]));
    let entry = &statement.entries[0];
    let counterparty = Counterparty {
        name: Some("Tuinvereniging De Spade".to_owned()),
        account: Some("BE23999000000229".to_owned()),
        bic: Some("LUNABEBB".to_owned()),
    };
    assert_eq!(entry.counterparty, Some(counterparty));
    assert_eq!(
        entry.remittance.as_deref(),
        Some("Contributie april, tuinvereniging lid 42")
    );
    assert_eq!(entry.end_to_end_id.as_deref(), Some("E2E-2026-0001"));
    let expected = [
        ("category_purpose", "SUPP"),
        ("counterparty_currency", "EUR"),
        ("detail", "0000"),
        ("globalisation", "0"),
        ("information", "Europese incasso, terugkerend"),
        ("purpose", "OTHR"),
        ("r_transaction", "1"),
        ("reason", "MD06"),
        ("sequence", "0001"),
        ("statement_sequence", "042"),
    ];
    assert_eq!(raw(entry), expected);
}

#[test]
fn a_counterparty_is_whatever_of_it_the_records_state() {
    let with = |more: &[String]| {
        let mut records = vec![movement("0001", "0000", "1", "000000000012500", &[])];
        records.extend_from_slice(more);
        one(&around(&records)).entries.remove(0)
    };
    let domestic = with(&[record(&[
        (1, "23"),
        (11, "999000000229 EUR"),
        (48, "Bakker"),
    ])]);
    let counterparty = domestic.counterparty.unwrap();
    assert_eq!(counterparty.account.as_deref(), Some("999000000229"));
    assert_eq!(
        (counterparty.name.as_deref(), counterparty.bic),
        (Some("Bakker"), None)
    );
    assert_eq!(
        domestic
            .raw
            .get("counterparty_currency")
            .map(String::as_str),
        Some("EUR")
    );
    let bank_only = with(&[record(&[(1, "22"), (64, "NOTPROVIDED"), (99, "LUNABEBB")])]);
    assert_eq!(bank_only.end_to_end_id, None);
    let counterparty = bank_only.counterparty.unwrap();
    assert_eq!(
        (
            counterparty.name,
            counterparty.account,
            counterparty.bic.as_deref()
        ),
        (None, None, Some("LUNABEBB"))
    );
    let silent = with(&[record(&[(1, "22")]), record(&[(1, "23")])]);
    assert_eq!((silent.counterparty, silent.remittance), (None, None));
    let both = with(&[
        record(&[(1, "23"), (48, "Bakker")]),
        record(&[(1, "22"), (99, "LUNABEBB")]),
    ]);
    let counterparty = both.counterparty.unwrap();
    assert_eq!(
        (counterparty.name.as_deref(), counterparty.bic.as_deref()),
        (Some("Bakker"), Some("LUNABEBB"))
    );
}

#[test]
fn a_belgian_payment_reference_is_written_as_a_transfer_form_prints_it() {
    let structured = |communication: &str| {
        let fields = [(62, "1"), (63, communication)];
        one(&around(&[movement(
            "0001",
            "0000",
            "0",
            "000000000012500",
            &fields,
        )]))
        .entries
        .remove(0)
    };
    let entry = structured("101123456789002");
    assert_eq!(entry.remittance.as_deref(), Some("+++123/4567/89002+++"));
    assert_eq!(
        entry.raw.get("structured_type").map(String::as_str),
        Some("101")
    );
    assert_eq!(
        entry
            .raw
            .get("structured_communication")
            .map(String::as_str),
        Some("123456789002")
    );
    assert_eq!(
        structured("102123456789002").remittance.as_deref(),
        Some("+++123/4567/89002+++")
    );
    let other = structured("127040426Betaling met kaart");
    assert_eq!(other.remittance, None);
    assert_eq!(
        other.raw.get("structured_type").map(String::as_str),
        Some("127")
    );
    let text = other
        .raw
        .get("structured_communication")
        .map(String::as_str);
    assert_eq!(text, Some("040426Betaling met kaart"));
    assert_eq!(structured("10112345678900").remittance, None);
    assert_eq!(structured("10112345678900X").remittance, None);
    assert_eq!(
        structured("10")
            .raw
            .get("structured_type")
            .map(String::as_str),
        Some("10")
    );
}

#[test]
fn a_total_whose_details_add_up_is_an_entry_per_detail() {
    let statement = one(&around(&[
        movement(
            "0001",
            "0000",
            "1",
            "000000000012500",
            &[(125, "1"), (63, "Verzamelopdracht")],
        ),
        movement(
            "0001",
            "0001",
            "1",
            "000000000010000",
            &[(63, "Factuur 101")],
        ),
        record(&[(1, "23"), (48, "Drukkerij Inktvlek")]),
        movement(
            "0001",
            "0002",
            "1",
            "000000000002500",
            &[(63, "Factuur 102")],
        ),
        movement("0002", "0000", "0", "000000000000100", &[]),
    ]));
    let told: Vec<(i64, Option<&str>, Option<&str>)> = statement
        .entries
        .iter()
        .map(|entry| {
            (
                entry.amount.minor(),
                entry.remittance.as_deref(),
                entry.raw.get("detail").map(String::as_str),
            )
        })
        .collect();
    let expected = [
        (-1000, Some("Factuur 101"), Some("0001")),
        (-250, Some("Factuur 102"), Some("0002")),
        (10, None, Some("0000")),
    ];
    assert_eq!(told, expected);
    let named = statement.entries[0]
        .counterparty
        .as_ref()
        .and_then(|other| other.name.as_deref());
    assert_eq!(named, Some("Drukkerij Inktvlek"));
    assert_eq!(statement.entries[0].raw.get("details"), None);
}

#[test]
fn a_total_whose_details_do_not_add_up_is_booked_once_and_whole() {
    let statement = one(&around(&[
        movement(
            "0001",
            "0000",
            "1",
            "000000000012500",
            &[(63, "Verzamelopdracht")],
        ),
        movement("0001", "0001", "1", "000000000010000", &[]),
        movement("0001", "0002", "1", "000000000002490", &[]),
    ]));
    assert_eq!(statement.entries.len(), 1);
    let entry = &statement.entries[0];
    assert_eq!(
        (entry.amount, entry.remittance.as_deref()),
        (euros(-1250), Some("Verzamelopdracht"))
    );
    assert_eq!(entry.raw.get("details").map(String::as_str), Some("2"));
}

#[test]
fn a_detail_with_no_total_before_it_is_an_entry() {
    let statement = one(&around(&[movement(
        "0001",
        "0001",
        "1",
        "000000000010000",
        &[],
    )]));
    assert_eq!(statement.entries[0].amount, euros(-1000));
    assert_eq!(statement.entries[0].raw.get("details"), None);
}

#[test]
fn every_statement_of_a_file_is_read_and_one_without_a_trailer_is_still_filed() {
    let read = attempt(&[
        header(),
        old("0", "000000001000000", "010426"),
        movement("0001", "0000", "1", "000000000012500", &[]),
        trailer(),
        header().replace("REF0000001", "REF0000002"),
        old("1", "000000000050000", "010426"),
        old("0", "000000000001000", "020426"),
        movement("0001", "0000", "0", "000000000000100", &[]),
        record(&[(1, "4"), (33, "Vrije mededeling")]),
        record(&[(1, "X")]),
    ])
    .unwrap();
    assert_eq!(read.len(), 3);
    let ids: Vec<Option<&str>> = read
        .iter()
        .map(|statement| statement.id.as_deref())
        .collect();
    assert_eq!(ids, [Some("REF0000001"), Some("REF0000002"), None]);
    let opening: Vec<Option<i64>> = read
        .iter()
        .map(|one| one.opening.map(|opening| opening.amount.minor()))
        .collect();
    assert_eq!(opening, [Some(100_000), Some(-5000), Some(100)]);
    let sizes: Vec<usize> = read
        .iter()
        .map(|statement| statement.entries.len())
        .collect();
    assert_eq!(sizes, [1, 0, 1]);
}

#[test]
fn an_account_is_read_in_each_of_its_four_layouts() {
    let read = |structure: &str, zone: &str| {
        let fields = [
            (1, "1"),
            (2, structure),
            (6, zone),
            (43, "0"),
            (44, "000000000000000"),
            (59, "010426"),
        ];
        attempt(&[header(), record(&fields)]).map(|read| read[0].account.clone().unwrap())
    };
    let account = |number: &str, code: &str| {
        Ok(Account {
            number: number.to_owned(),
            currency: Currency::new(code),
        })
    };
    assert_eq!(
        read("0", "999000000118 EUR"),
        account("999000000118", "EUR")
    );
    assert_eq!(
        read("1", &format!("{:<34}USD", "0012345678")),
        account("0012345678", "USD")
    );
    assert_eq!(
        read("2", &format!("{IBAN:<31}   EUR")),
        account(IBAN, "EUR")
    );
    assert_eq!(
        read("3", &format!("{:<34}JPY", "NL45LUNA0000000001")),
        account("NL45LUNA0000000001", "JPY")
    );
    assert_eq!(
        read("0", "             EUR"),
        Err(Error::NoAccount { line: 2 })
    );
    assert_eq!(read("3", IBAN), Err(Error::BadCurrency { line: 2 }));
    assert_eq!(
        read("3", &format!("{IBAN:<34}E1R")),
        Err(Error::BadCurrency { line: 2 })
    );
}

#[test]
fn an_amount_is_three_decimals_with_its_sign_before_it() {
    let amount = |sign: &str, digits: &str| {
        attempt(&around(&[movement("0001", "0000", sign, digits, &[])]))
            .map(|read| read[0].entries[0].amount.minor())
    };
    assert_eq!(amount("0", "000000000012340"), Ok(1234));
    assert_eq!(amount("1", "000000000012340"), Ok(-1234));
    assert_eq!(
        amount("0", "000000000012345"),
        Err(Error::BadAmount { line: 3 })
    );
    assert_eq!(
        amount("0", "00000000001234 "),
        Err(Error::BadAmount { line: 3 })
    );
    assert_eq!(
        amount("2", "000000000012340"),
        Err(Error::BadDirection { line: 3 })
    );
    assert_eq!(
        amount(" ", "000000000012340"),
        Err(Error::BadDirection { line: 3 })
    );
    let yen = format!("{IBAN:<34}JPY");
    let fields = [
        (1, "1"),
        (2, "3"),
        (6, yen.as_str()),
        (43, "0"),
        (44, "999999999999999"),
        (59, "010426"),
    ];
    assert_eq!(
        attempt(&[header(), record(&fields)]),
        Err(Error::BadAmount { line: 2 })
    );
}

#[test]
fn a_record_that_cannot_be_read_refuses_the_file_with_its_line() {
    let bad_day = movement("0001", "0000", "0", "000000000012340", &[(48, "310426")]);
    assert_eq!(
        attempt(&around(&[bad_day])),
        Err(Error::BadDate { line: 3 })
    );
    let bad_entry = movement("0001", "0000", "0", "000000000012340", &[(116, "31042x")]);
    assert_eq!(
        attempt(&around(&[bad_entry])),
        Err(Error::BadDate { line: 3 })
    );
    let undated = attempt(&[header(), old("0", "000000001000000", "000000")]);
    assert_eq!(undated, Err(Error::NoDate { line: 2 }));
    let unbalanced = attempt(&[header(), old("0", "0000000010000", "010426")]);
    assert_eq!(unbalanced, Err(Error::BadAmount { line: 2 }));
    let closing = |sign: &str, amount: &str, day: &str| {
        attempt(&[
            header(),
            old("0", "000000001000000", "010426"),
            new(sign, amount, day),
        ])
    };
    assert_eq!(
        closing("0", "000000001000000", "000000"),
        Err(Error::NoDate { line: 3 })
    );
    assert_eq!(
        closing("0", "000000001000000", "320426"),
        Err(Error::BadDate { line: 3 })
    );
    assert_eq!(
        closing("0", "00000000100000x", "050426"),
        Err(Error::BadAmount { line: 3 })
    );
    assert_eq!(
        closing("9", "000000001000000", "050426"),
        Err(Error::BadDirection { line: 3 })
    );
    let trimmed = movement("0001", "0000", "0", "000000000012340", &[]);
    let trimmed = trimmed.split_at(40).0.to_owned();
    assert_eq!(
        attempt(&around(&[trimmed])),
        Err(Error::BadAmount { line: 3 })
    );
}

#[test]
fn a_record_that_comes_before_what_it_belongs_to_is_refused() {
    let entry = movement("0001", "0000", "0", "000000000012340", &[]);
    assert_eq!(
        attempt(&[header(), entry.clone()]),
        Err(Error::NoAccount { line: 2 })
    );
    let closing = new("0", "000000001000000", "050426");
    assert_eq!(
        attempt(&[header(), closing]),
        Err(Error::NoAccount { line: 2 })
    );
    assert_eq!(
        attempt(&[header(), trailer(), entry]),
        Err(Error::NoAccount { line: 3 })
    );
    for part in ["22", "23", "31", "32", "33"] {
        let orphan = attempt(&[
            header(),
            old("0", "000000001000000", "010426"),
            record(&[(1, part)]),
        ]);
        assert_eq!(orphan, Err(Error::Malformed { line: 3 }), "{part}");
        assert_eq!(
            attempt(&[header(), record(&[(1, part)])]),
            Err(Error::NoAccount { line: 2 })
        );
    }
}

#[test]
fn a_file_that_does_not_open_with_a_header_is_not_coda() {
    let other = |text: &str| read(text.as_bytes(), &options());
    assert_eq!(other(""), Err(Error::NotThisFormat));
    assert_eq!(other("\n  \n"), Err(Error::NotThisFormat));
    assert_eq!(
        other("Date,Amount\n2026-04-03,1.00\n"),
        Err(Error::NotThisFormat)
    );
    assert_eq!(other("0,1,2\n"), Err(Error::NotThisFormat));
    assert_eq!(
        attempt(&[old("0", "000000001000000", "010426")]),
        Err(Error::NotThisFormat)
    );
    assert_eq!(attempt(&[header()]).map(|read| read.len()), Ok(1));
    let short = header().split_at(65).0.to_owned();
    assert_eq!(
        attempt(&[format!("\n{short}")]).map(|read| read.len()),
        Ok(1)
    );
    let shorter = header().split_at(64).0.to_owned();
    assert_eq!(attempt(&[shorter]), Err(Error::NotThisFormat));
}

#[test]
fn a_line_longer_than_a_record_is_malformed() {
    let long = format!("{} ", movement("0001", "0000", "0", "000000000012340", &[]));
    assert_eq!(attempt(&around(&[long])), Err(Error::Malformed { line: 3 }));
    assert_eq!(
        attempt(&[format!("{}x", header())]),
        Err(Error::Malformed { line: 1 })
    );
    let crlf = file(&around(&[])).replace('\n', "\r\n");
    assert_eq!(
        read(crlf.as_bytes(), &options()).map(|read| read.len()),
        Ok(1)
    );
}

#[test]
fn a_two_digit_year_is_read_around_the_year_of_the_reading() {
    let records = [header(), old("0", "000000001000000", "311299")];
    let read = read(file(&records).as_bytes(), &Options::in_year(2000)).unwrap();
    assert_eq!(
        read[0].opening.map(|opening| opening.date),
        Some(ymd(1999, 12, 31))
    );
}

#[test]
fn the_ceilings_are_held() {
    let two = file(&around(&[
        movement("0001", "0000", "0", "000000000012340", &[]),
        movement("0002", "0000", "0", "000000000012340", &[]),
    ]));
    let with = |ceilings: Ceilings| {
        read(
            two.as_bytes(),
            &Options {
                ceilings,
                year: 2026,
            },
        )
    };
    let entries = with(Ceilings {
        entries: 1,
        ..Ceilings::default()
    });
    assert_eq!(entries, Err(Error::TooManyEntries { limit: 1 }));
    let exact = with(Ceilings {
        entries: 2,
        ..Ceilings::default()
    });
    assert_eq!(exact.map(|read| read[0].entries.len()), Ok(2));
    let bytes = with(Ceilings {
        bytes: 100,
        ..Ceilings::default()
    });
    assert_eq!(bytes, Err(Error::TooLarge { limit: 100 }));
    let lines = with(Ceilings {
        lines: 3,
        ..Ceilings::default()
    });
    assert_eq!(lines, Err(Error::TooManyLines { limit: 3 }));
    let line = with(Ceilings {
        line: 100,
        ..Ceilings::default()
    });
    assert_eq!(
        line,
        Err(Error::LineTooLong {
            line: 1,
            limit: 100
        })
    );
}

#[test]
fn a_file_in_windows_1252_keeps_its_names_as_text() {
    let mut bytes = file(&[
        header(),
        old("0", "000000001000000", "010426"),
        movement("0001", "0000", "0", "000000000012340", &[]),
    ])
    .into_bytes();
    let mut part = record(&[(1, "23"), (48, "Caf? De Pauw")]).into_bytes();
    let at = part.iter().position(|byte| *byte == b'?').unwrap();
    part[at] = 0xE9;
    bytes.extend_from_slice(&part);
    let read = read(&bytes, &options()).unwrap();
    let counterparty = read[0].entries[0].counterparty.clone().unwrap();
    assert_eq!(counterparty.name.as_deref(), Some("Café De Pauw"));
}

#[test]
fn bytes_that_are_no_statement_never_panic() {
    let base = file(&around(&[
        movement(
            "0001",
            "0000",
            "1",
            "000000000012500",
            &[(62, "1"), (63, "101123456789002")],
        ),
        record(&[(1, "22"), (99, "LUNABEBB")]),
        record(&[(1, "23"), (48, "Bakker")]),
        movement("0001", "0001", "1", "000000000012500", &[]),
        new("0", "000000001237500", "050426"),
    ]))
    .into_bytes();
    let alphabet = b"0123456789 \nEURx\xE9";
    let mut seed: u32 = 0x9E37_79B9;
    let mut next = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize
    };
    for _ in 0..600 {
        let mut bytes = base.clone();
        for _ in 0..4 {
            let at = next() % bytes.len();
            bytes[at] = alphabet[next() % alphabet.len()];
        }
        let _ = read(&bytes, &options());
    }
}

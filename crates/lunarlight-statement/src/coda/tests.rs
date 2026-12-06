use super::*;
use crate::ceiling::Ceilings;
use crate::model::{Counterparty, Remark};

mod groups;

const IBAN: &str = "BE50999000000118";

/// A record of 128 characters with `fields` at their places, counted
/// from one, and blanks everywhere else.
fn record(fields: &[(usize, &str)]) -> String {
    let mut characters = vec![' '; WIDTH];
    for (from, text) in fields {
        for (offset, character) in text.chars().enumerate() {
            characters[from.saturating_sub(1).saturating_add(offset)] = character;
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

/// A record that adds to the movement `0001` `0000`.
fn part(article: &str, more: &[(usize, &str)]) -> String {
    let mut fields = vec![(1, article), (3, "00010000")];
    fields.extend_from_slice(more);
    record(&fields)
}

/// The trailer of the statement `records` ends in: how many records the
/// standard counts, and what the movements with detail number `0000` took
/// out and brought in.
fn trailer_for(records: &[String]) -> String {
    let (mut count, mut debit, mut credit) = (0_usize, 0_u64, 0_u64);
    for record in records.iter().rev().take_while(|one| !one.starts_with('0')) {
        if record.starts_with(['1', '2', '3', '8']) {
            count = count.saturating_add(1);
        }
        if record.starts_with("21") && record.get(6..10) == Some("0000") {
            let amount = record.get(32..47).and_then(|digits| digits.parse().ok());
            let amount: u64 = amount.unwrap_or_default();
            if record.get(31..32) == Some("1") {
                debit = debit.saturating_add(amount);
            } else {
                credit = credit.saturating_add(amount);
            }
        }
    }
    trailer(
        &format!("{count:06}"),
        &format!("{debit:015}"),
        &format!("{credit:015}"),
    )
}

fn trailer(count: &str, debit: &str, credit: &str) -> String {
    record(&[(1, "9"), (17, count), (23, debit), (38, credit), (128, "2")])
}

/// `records` and the trailer that is true of them.
fn closed(records: &[String]) -> Vec<String> {
    let mut all = records.to_vec();
    all.push(trailer_for(records));
    all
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

/// A statement of `movements` between a header, an old balance and the
/// trailer that is true of them.
fn around(movements: &[String]) -> Vec<String> {
    let mut records = vec![header(), old("0", "000000001000000", "010426")];
    records.extend_from_slice(movements);
    closed(&records)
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
    let statement = one(&closed(&[
        header(),
        old("0", "000000001000000", "010426"),
        movement("0001", "0000", "1", "000000000012500", &[]),
        movement("0002", "0000", "0", "000000000250000", &[]),
        new("0", "000000001237500", "050426"),
    ]));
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
fn a_statement_is_numbered_as_the_coded_statement_and_else_as_the_paper_one() {
    let numbered = |paper: &str, coded: &str| {
        let fields = [
            (1, "13"),
            (3, paper),
            (6, IBAN),
            (40, "EUR"),
            (43, "0"),
            (44, "000000000000000"),
            (59, "010426"),
            (126, coded),
        ];
        one(&closed(&[header(), record(&fields)])).sequence
    };
    assert_eq!(numbered("042", "017").as_deref(), Some("017"));
    assert_eq!(numbered("042", "000").as_deref(), Some("042"));
    assert_eq!(numbered("042", "   ").as_deref(), Some("042"));
    assert_eq!(numbered("000", "000"), None);
    assert_eq!(numbered("   ", "   "), None);
}

#[test]
fn a_header_without_a_file_reference_heads_a_statement_without_an_id() {
    let bare = header().replace("REF0000001", "          ");
    let statement = one(&closed(&[bare, old("0", "000000001000000", "010426")]));
    assert_eq!(statement.id, None);
    assert_eq!((statement.closing, statement.period), (None, None));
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
        part(
            "22",
            &[
                (11, "il, tuinvereniging"),
                (64, "E2E-2026-0001"),
                (99, "LUNABEBB"),
                (113, "1"),
                (114, "MD06"),
                (118, "SUPP"),
                (122, "OTHR"),
            ],
        ),
        part(
            "23",
            &[
                (11, &iban),
                (48, "Tuinvereniging De Spade"),
                (83, " lid 42"),
            ],
        ),
        part(
            "31",
            &[
                (11, "BANKREF00000000000001"),
                (32, "00150000"),
                (40, "0"),
                (41, "Europese"),
            ],
        ),
        part("32", &[(11, " incasso,")]),
        part("33", &[(11, " terugkerend")]),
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
    let bank_only = with(&[part("22", &[(64, "NOTPROVIDED"), (99, "LUNABEBB")])]);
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
    let silent = with(&[part("22", &[]), part("23", &[])]);
    assert_eq!((silent.counterparty, silent.remittance), (None, None));
    let both = with(&[
        part("23", &[(48, "Bakker")]),
        part("22", &[(99, "LUNABEBB")]),
    ]);
    let counterparty = both.counterparty.unwrap();
    assert_eq!(
        (counterparty.name.as_deref(), counterparty.bic.as_deref()),
        (Some("Bakker"), Some("LUNABEBB"))
    );
}

#[test]
fn the_account_of_the_other_side_is_read_whatever_layout_its_payment_had() {
    let read = |zone: &str| {
        let entry = one(&around(&[
            movement("0001", "0000", "1", "000000000012500", &[]),
            part("23", &[(11, zone), (48, "Bakker")]),
        ]))
        .entries
        .remove(0);
        let currency = entry.raw.get("counterparty_currency").cloned();
        (entry.counterparty.and_then(|other| other.account), currency)
    };
    let told = |number: &str, currency: Option<&str>| {
        (Some(number.to_owned()), currency.map(str::to_owned))
    };
    assert_eq!(read("999000000229 EUR"), told("999000000229", Some("EUR")));
    assert_eq!(read("999000000229"), told("999000000229", None));
    assert_eq!(
        read(&format!("{:<34}USD", "NL45LUNA0000000001")),
        told("NL45LUNA0000000001", Some("USD"))
    );
    assert_eq!(
        read(&format!("{:<31}   EUR", "BE23999000000229")),
        told("BE23999000000229", Some("EUR"))
    );
    assert_eq!(read("BE23999000000229"), told("BE23999000000229", None));
    // Only a number of twelve characters is the Belgian layout, whose
    // currency stands right after it.
    assert_eq!(read("0012345678   EUR"), told("0012345678", None));
    assert_eq!(
        read(&format!("{:<34}CHF", "0012345678")),
        told("0012345678", Some("CHF"))
    );
    assert_eq!(read(""), (None, None));
}

#[test]
fn a_structured_reference_is_written_as_the_payer_wrote_it() {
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
    let noted = |entry: &Entry, name: &str| entry.raw.get(name).cloned();
    let entry = structured("101123456789002");
    assert_eq!(entry.remittance.as_deref(), Some("+++123/4567/89002+++"));
    assert_eq!(noted(&entry, "structured_type").as_deref(), Some("101"));
    assert_eq!(
        noted(&entry, "structured_communication").as_deref(),
        Some("123456789002")
    );
    assert_eq!(
        structured("102123456789002").remittance.as_deref(),
        Some("+++123/4567/89002+++")
    );
    let creditor = structured("100RF18539007547034");
    assert_eq!(creditor.remittance.as_deref(), Some("RF18539007547034"));
    assert_eq!(structured("100123456789002").remittance, None);
    assert_eq!(structured("101RF18539007547034").remittance, None);
    let other = structured("127040426Betaling met kaart");
    assert_eq!(other.remittance, None);
    assert_eq!(noted(&other, "structured_type").as_deref(), Some("127"));
    assert_eq!(
        noted(&other, "structured_communication").as_deref(),
        Some("040426Betaling met kaart")
    );
    assert_eq!(structured("10112345678900").remittance, None);
    assert_eq!(structured("10112345678900X").remittance, None);
    assert_eq!(
        noted(&structured("10"), "structured_type").as_deref(),
        Some("10")
    );
}

#[test]
fn every_statement_of_a_file_is_read() {
    let mut records = closed(&[
        header(),
        old("0", "000000001000000", "010426"),
        movement("0001", "0000", "1", "000000000012500", &[]),
    ]);
    records.extend(closed(&[
        header().replace("REF0000001", "REF0000002"),
        old("1", "000000000050000", "010426"),
        new("1", "000000000050000", "020426"),
        record(&[(1, "4"), (33, "Vrije mededeling")]),
    ]));
    let read = attempt(&records).unwrap();
    let ids: Vec<Option<&str>> = read
        .iter()
        .map(|statement| statement.id.as_deref())
        .collect();
    assert_eq!(ids, [Some("REF0000001"), Some("REF0000002")]);
    let opening: Vec<Option<i64>> = read
        .iter()
        .map(|one| one.opening.map(|opening| opening.amount.minor()))
        .collect();
    assert_eq!(opening, [Some(100_000), Some(-5000)]);
    let sizes: Vec<usize> = read
        .iter()
        .map(|statement| statement.entries.len())
        .collect();
    assert_eq!(sizes, [1, 0]);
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
        attempt(&closed(&[header(), record(&fields)])).map(|read| read[0].account.clone().unwrap())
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
    let unknown = format!("{IBAN:<34}EUR");
    assert_eq!(read("4", &unknown), Err(Error::Malformed { line: 2 }));
    assert_eq!(read(" ", &unknown), Err(Error::Malformed { line: 2 }));
}

#[test]
fn the_new_balance_is_of_the_account_the_old_one_named() {
    let closing = |zone: &str| {
        let fields = [
            (1, "8"),
            (2, "042"),
            (5, zone),
            (42, "0"),
            (43, "000000001000000"),
            (58, "050426"),
        ];
        attempt(&closed(&[
            header(),
            old("0", "000000001000000", "010426"),
            record(&fields),
        ]))
        .map(|read| read[0].closing.map(|closing| closing.amount.minor()))
    };
    assert_eq!(closing(&format!("{IBAN:<34}EUR")), Ok(Some(100_000)));
    assert_eq!(
        closing(&format!("{:<34}EUR", "BE23999000000229")),
        Err(Error::Malformed { line: 3 })
    );
    assert_eq!(closing(""), Err(Error::Malformed { line: 3 }));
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
    let bare = trailer("000000", "000000000000000", "000000000000000");
    assert_eq!(
        attempt(&[header(), bare]),
        Err(Error::NoAccount { line: 2 })
    );
    for article in ["22", "23", "31", "32", "33"] {
        let orphan = attempt(&[
            header(),
            old("0", "000000001000000", "010426"),
            part(article, &[]),
        ]);
        assert_eq!(orphan, Err(Error::Malformed { line: 3 }), "{article}");
        assert_eq!(
            attempt(&[header(), part(article, &[])]),
            Err(Error::NoAccount { line: 2 })
        );
        // A part repeats the numbers of the movement it adds to.
        let other = attempt(&around(&[
            entry.clone(),
            record(&[(1, article), (3, "00010001")]),
        ]));
        assert_eq!(other, Err(Error::Malformed { line: 4 }), "{article}");
    }
}

#[test]
fn a_file_that_does_not_open_with_a_header_of_version_two_is_not_coda() {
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
    let short = header().split_at(127).0.to_owned();
    assert_eq!(attempt(&[short]), Err(Error::NotThisFormat));
    assert_eq!(
        attempt(&[format!("{}2", header())]),
        Err(Error::NotThisFormat)
    );
    let first = format!("{}1", header().split_at(127).0);
    assert_eq!(attempt(&[first]), Err(Error::NotThisFormat));
    let after_blanks = format!("\n{}", file(&around(&[])));
    assert_eq!(other(&after_blanks).map(|read| read.len()), Ok(1));
}

#[test]
fn a_line_that_is_not_as_wide_as_a_record_is_malformed() {
    let entry = movement("0001", "0000", "0", "000000000012340", &[]);
    let long = format!("{entry} ");
    assert_eq!(attempt(&around(&[long])), Err(Error::Malformed { line: 3 }));
    let trimmed = entry.split_at(127).0.to_owned();
    assert_eq!(
        attempt(&around(&[trimmed])),
        Err(Error::Malformed { line: 3 })
    );
    let crlf = file(&around(&[])).replace('\n', "\r\n");
    assert_eq!(
        read(crlf.as_bytes(), &options()).map(|read| read.len()),
        Ok(1)
    );
}

#[test]
fn a_two_digit_year_is_read_around_the_year_of_the_reading() {
    let records = closed(&[header(), old("0", "000000001000000", "311299")]);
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
    let mut bytes = file(&around(&[
        movement("0001", "0000", "0", "000000000012340", &[]),
        part("23", &[(48, "Caf? De Pauw")]),
    ]))
    .into_bytes();
    let at = bytes.iter().position(|byte| *byte == b'?').unwrap();
    bytes[at] = 0xE9;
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
            &[(54, "1"), (62, "1"), (63, "101123456789002")],
        ),
        part("22", &[(99, "LUNABEBB")]),
        part("23", &[(48, "Bakker")]),
        movement("0001", "0001", "1", "000000000012500", &[(54, "5")]),
        new("0", "000000001237500", "050426"),
    ]))
    .into_bytes();
    assert_eq!(read(&base, &options()).map(|read| read.len()), Ok(1));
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

use super::*;
use crate::ceiling::Ceilings;
use crate::model::Direction;

const HEADER: &str = "\"Datum\",\"Tijd\",\"Tijdzone\",\"Naam\",\"Omschrijving\",\"Valuta\",\"Bruto \",\
                      \"Kosten \",\"Netto\",\"Saldo\",\"Transactiereferentie\",\"Bankrekening\",\
                      \"Reference Txn ID\"";
const PAYMENT: &str = "Express Checkout-betaling";
const CONVERSION: &str = "Algemene valutaomrekening";

/// One row: day, name, event, currency, gross, fee, net, id, reference.
fn row(cells: [&str; 9]) -> String {
    let [day, name, event, currency, gross, fee, net, id, reference] = cells;
    format!(
        "\"{day}\",\"10:00:00\",\"CET\",\"{name}\",\"{event}\",\"{currency}\",\"{gross}\",\"{fee}\",\
         \"{net}\",\"0,00\",\"{id}\",\"\",\"{reference}\"\n"
    )
}

fn payment(id: &str, currency: &str, gross: &str) -> String {
    row([
        "4/3/2026",
        "Paper Mill Ltd",
        PAYMENT,
        currency,
        gross,
        "",
        "",
        id,
        "",
    ])
}

fn conversion(id: &str, currency: &str, gross: &str, reference: &str) -> String {
    row([
        "4/3/2026", "", CONVERSION, currency, gross, "", "", id, reference,
    ])
}

fn options() -> Options {
    Options::in_year(2026)
}

fn attempt(rows: &str) -> Result<Vec<Statement>, Error> {
    read(format!("{HEADER}\n{rows}").as_bytes(), &options())
}

fn statement(rows: &str) -> Statement {
    let mut read = attempt(rows).unwrap();
    assert_eq!(read.len(), 1);
    read.remove(0)
}

fn money(minor: i64, code: &str) -> Money {
    Money::new(minor, Currency::new(code).unwrap()).unwrap()
}

/// Each entry as its amount, what it settled at and its kind.
fn told(statement: &Statement) -> Vec<(Money, Option<Money>, Option<&str>)> {
    let entries = statement.entries.iter();
    entries
        .map(|entry| (entry.amount, entry.settled, entry.kind.as_deref()))
        .collect()
}

#[test]
fn a_payment_is_an_entry_with_what_its_row_states() {
    let rows = "\"4/3/2026\",\"10:00:00\",\"CET\",\"Fietsenwinkel Trapper\",\"Express Checkout-betaling\",\
                \"EUR\",\"-1.249,99\",\"0,00\",\"-1.249,99\",\"0,00\",\"PAY-1\",\"NL61LUNA0000000004\",\"\"\n";
    let statement = statement(rows);
    assert_eq!(
        (
            statement.account.as_ref(),
            statement.opening,
            statement.closing
        ),
        (None, None, None)
    );
    assert_eq!(statement.remarks.len(), 0);
    assert_eq!(statement.entries.len(), 1);
    let entry = &statement.entries[0];
    assert_eq!(entry.booked.to_string(), "2026-04-03");
    assert_eq!(
        (entry.amount, entry.direction),
        (money(-124_999, "EUR"), Direction::Debit)
    );
    assert_eq!(
        (entry.settled, entry.value_date, entry.remittance.as_ref()),
        (None, None, None)
    );
    assert_eq!(entry.kind.as_deref(), Some(PAYMENT));
    assert_eq!(entry.bank_reference.as_deref(), Some("PAY-1"));
    let counterparty = Counterparty {
        name: Some("Fietsenwinkel Trapper".to_owned()),
        account: Some("NL61LUNA0000000004".to_owned()),
        bic: None,
    };
    assert_eq!(entry.counterparty, Some(counterparty));
    let keys: Vec<&str> = entry.raw.keys().map(String::as_str).collect();
    let expected = [
        "Bankrekening",
        "Bruto",
        "Datum",
        "Kosten",
        "Naam",
        "Netto",
        "Omschrijving",
        "Saldo",
        "Tijd",
        "Tijdzone",
        "Transactiereferentie",
        "Valuta",
    ];
    assert_eq!(keys, expected);
}

#[test]
fn a_row_that_names_nobody_has_no_counterparty_and_a_day_may_be_iso() {
    let statement = statement(&row([
        "2026-04-03",
        "",
        "Bankstorting",
        "EUR",
        "50,00",
        "",
        "",
        "",
        "",
    ]));
    let entry = &statement.entries[0];
    assert_eq!(
        (entry.counterparty.as_ref(), entry.bank_reference.as_ref()),
        (None, None)
    );
    assert_eq!(entry.booked.to_string(), "2026-04-03");
    assert_eq!(entry.amount, money(5000, "EUR"));
    assert_eq!(entry.raw.get("conversion_ids"), None);
}

#[test]
fn a_fee_is_an_entry_of_its_own_after_its_payment() {
    let rows = row([
        "4/3/2026", "Koper", PAYMENT, "EUR", "100,00", "ignored", "97,10", "PAY-1", "",
    ]);
    let statement = statement(&rows);
    let expected = [
        (money(10_000, "EUR"), None, Some(PAYMENT)),
        (money(-290, "EUR"), None, Some("Kosten")),
    ];
    assert_eq!(told(&statement), expected);
    let fee = &statement.entries[1];
    assert_eq!(fee.bank_reference.as_deref(), Some("PAY-1"));
    assert_eq!(fee.counterparty, statement.entries[0].counterparty);
    assert_eq!(
        (fee.booked, fee.raw.len()),
        (statement.entries[0].booked, 0)
    );
}

#[test]
fn the_fee_column_is_read_where_the_net_amount_is_not() {
    let fees = |fee: &str, net: &str| {
        let rows = row([
            "4/3/2026", "Koper", PAYMENT, "EUR", "100,00", fee, net, "PAY-1", "",
        ]);
        let statement = statement(&rows);
        let entries = statement.entries.iter();
        (
            entries
                .map(|entry| entry.amount.minor())
                .collect::<Vec<_>>(),
            statement.remarks,
        )
    };
    assert_eq!(fees("-2,90", ""), (vec![10_000, -290], vec![]));
    assert_eq!(fees("-2,90", "netto"), (vec![10_000, -290], vec![]));
    assert_eq!(fees("0,00", ""), (vec![10_000], vec![]));
    assert_eq!(fees("", ""), (vec![10_000], vec![]));
    assert_eq!(fees("", "100,00"), (vec![10_000], vec![]));
    assert_eq!(
        fees("gratis", ""),
        (vec![], vec![Remark::Unreadable { lines: vec![2] }])
    );
    let most = "9.999.999.999.999,99";
    let rows = row([
        "4/3/2026",
        "",
        PAYMENT,
        "EUR",
        &format!("-{most}"),
        "",
        most,
        "P",
        "",
    ]);
    assert_eq!(
        statement(&rows).remarks,
        [Remark::Unreadable { lines: vec![2] }]
    );
}

#[test]
fn holds_are_left_out_and_counted_and_a_row_of_no_event_is_passed_over() {
    let mut rows = String::new();
    for event in [
        "Hold",
        "Authorization",
        "Reserve",
        "Reversal of General Account Hold",
        "",
    ] {
        rows.push_str(&row([
            "4/3/2026", "", event, "EUR", "-5,00", "", "", "H", "",
        ]));
    }
    rows.push_str(&payment("PAY-1", "EUR", "-5,00"));
    let statement = statement(&rows);
    assert_eq!(
        told(&statement),
        [(money(-500, "EUR"), None, Some(PAYMENT))]
    );
    assert_eq!(statement.remarks, [Remark::NotBooked { count: 4 }]);
}

#[test]
fn every_event_of_the_profile_is_a_payment_and_any_other_refuses_the_file() {
    for event in DUTCH.payments {
        let statement = statement(&row(["4/3/2026", "", event, "EUR", "1,00", "", "", "", ""]));
        assert_eq!(statement.entries[0].kind.as_deref(), Some(*event));
    }
    let unknown = format!(
        "{}{}",
        payment("PAY-1", "EUR", "-5,00"),
        row([
            "4/3/2026",
            "",
            "Mobiele betaling",
            "EUR",
            "1,00",
            "",
            "",
            "",
            ""
        ])
    );
    assert_eq!(attempt(&unknown), Err(Error::UnknownEvent { line: 3 }));
    let lower = row(["4/3/2026", "", "hold", "EUR", "1,00", "", "", "", ""]);
    assert_eq!(attempt(&lower), Err(Error::UnknownEvent { line: 2 }));
}

#[test]
fn a_payment_in_another_currency_settles_at_the_wallets_leg_of_its_conversion() {
    let rows = format!(
        "{}{}{}",
        payment("PAY-1", "USD", "-10,00"),
        conversion("CNV-1", "USD", "10,00", "PAY-1"),
        conversion("CNV-2", "EUR", "-9,20", "PAY-1"),
    );
    let statement = statement(&rows);
    let expected = [(money(-1000, "USD"), Some(money(-920, "EUR")), Some(PAYMENT))];
    assert_eq!(told(&statement), expected);
    assert_eq!(statement.entries[0].moved(), money(-920, "EUR"));
    assert_eq!(statement.entries[0].direction, Direction::Debit);
    let ids = statement.entries[0]
        .raw
        .get("conversion_ids")
        .map(String::as_str);
    assert_eq!(ids, Some("CNV-1 CNV-2"));
    assert_eq!(statement.remarks.len(), 0);
}

#[test]
fn money_received_in_another_currency_settles_as_money_in() {
    let rows = format!(
        "{}{}{}",
        conversion("CNV-1", "USD", "-10,00", "PAY-1"),
        conversion("CNV-2", "EUR", "9,20", "PAY-1"),
        payment("PAY-1", "USD", "10,00"),
    );
    let expected = [(money(1000, "USD"), Some(money(920, "EUR")), Some(PAYMENT))];
    assert_eq!(told(&statement(&rows)), expected);
}

/// A payment in dollars whose conversion shows that the wallet holds
/// euros: lines two to four of a file it opens.
fn shown() -> String {
    format!(
        "{}{}{}",
        payment("PAY-9", "USD", "-10,00"),
        conversion("CNV-8", "USD", "10,00", "PAY-9"),
        conversion("CNV-9", "EUR", "-9,20", "PAY-9"),
    )
}

#[test]
fn a_row_on_the_wallets_side_takes_the_amount_its_conversion_says_it_was_for() {
    // The first payment shows the wallet holds euros, so the second is the
    // wallet's side of a payment in dollars.
    let rows = format!(
        "{}{}{}",
        shown(),
        payment("PAY-1", "EUR", "-9,20"),
        conversion("CNV-1", "USD", "10,00", "PAY-1"),
    );
    let read = statement(&rows);
    assert_eq!(
        told(&read)[1],
        (money(-1000, "USD"), Some(money(-920, "EUR")), Some(PAYMENT))
    );
    assert_eq!(read.remarks.len(), 0);
}

#[test]
fn the_wallet_another_payment_shows_settles_a_payment_whose_conversion_is_not_whole() {
    let rows = format!(
        "{}{}{}",
        shown(),
        payment("PAY-3", "USD", "-5,00"),
        conversion("CNV-4", "EUR", "-4,60", "PAY-3")
    );
    let read = statement(&rows);
    assert_eq!(
        told(&read)[1],
        (money(-500, "USD"), Some(money(-460, "EUR")), Some(PAYMENT))
    );
    assert_eq!(read.remarks.len(), 0);
}

#[test]
fn a_payment_is_never_taken_for_the_wallets_side_where_no_wallet_is_shown() {
    let rows = format!(
        "{}{}",
        payment("PAY-1", "EUR", "-9,20"),
        conversion("CNV-1", "USD", "10,00", "PAY-1"),
    );
    let read = statement(&rows);
    assert_eq!(told(&read), [(money(-920, "EUR"), None, Some(PAYMENT))]);
    assert_eq!(read.remarks, [Remark::Unsettled { lines: vec![2] }]);
    let ids = read.entries[0].raw.get("conversion_ids");
    assert_eq!(ids.map(String::as_str), Some("CNV-1"));
}

#[test]
fn two_payments_that_show_different_wallets_decide_nothing_for_a_third() {
    let rows = format!(
        "{}{}{}{}{}{}{}{}",
        payment("PAY-1", "USD", "-10,00"),
        conversion("CNV-1", "USD", "10,00", "PAY-1"),
        conversion("CNV-2", "EUR", "-9,20", "PAY-1"),
        payment("PAY-2", "USD", "-10,00"),
        conversion("CNV-3", "USD", "10,00", "PAY-2"),
        conversion("CNV-4", "GBP", "-8,00", "PAY-2"),
        payment("PAY-3", "USD", "-5,00"),
        conversion("CNV-5", "EUR", "-4,60", "PAY-3"),
    );
    let read = statement(&rows);
    assert_eq!(told(&read)[0].1, Some(money(-920, "EUR")));
    assert_eq!(told(&read)[1].1, Some(money(-800, "GBP")));
    assert_eq!(told(&read)[2], (money(-500, "USD"), None, Some(PAYMENT)));
    assert_eq!(read.remarks, [Remark::Unsettled { lines: vec![8] }]);
}

#[test]
fn a_conversion_that_does_not_say_one_thing_settles_nothing() {
    let after = |rows: &str| {
        let read = statement(&format!("{}{rows}", shown()));
        let entry = &read.entries[1];
        ((entry.amount, entry.settled), read.remarks.clone())
    };
    let unsettled = |minor: i64, code: &str| {
        (
            (money(minor, code), None),
            vec![Remark::Unsettled { lines: vec![5] }],
        )
    };
    // Legs in two currencies that are not the payment's.
    let two = format!(
        "{}{}{}{}",
        payment("PAY-1", "USD", "-10,00"),
        conversion("CNV-1", "USD", "10,00", "PAY-1"),
        conversion("CNV-2", "EUR", "-4,60", "PAY-1"),
        conversion("CNV-3", "GBP", "-4,00", "PAY-1"),
    );
    assert_eq!(after(&two), unsettled(-1000, "USD"));
    // Two legs in the wallet's currency.
    let twice = format!(
        "{}{}{}",
        payment("PAY-1", "USD", "-10,00"),
        conversion("CNV-1", "EUR", "-4,60", "PAY-1"),
        conversion("CNV-2", "EUR", "-4,60", "PAY-1"),
    );
    assert_eq!(after(&twice), unsettled(-1000, "USD"));
    // Only the leg that restates the payment.
    let restated = format!(
        "{}{}",
        payment("PAY-1", "USD", "-10,00"),
        conversion("CNV-1", "USD", "10,00", "PAY-1"),
    );
    assert_eq!(after(&restated), unsettled(-1000, "USD"));
    // A leg in neither the payment's currency nor the wallet's.
    let neither = format!(
        "{}{}",
        payment("PAY-1", "GBP", "-8,00"),
        conversion("CNV-1", "USD", "10,00", "PAY-1"),
    );
    assert_eq!(after(&neither), unsettled(-800, "GBP"));
    // A row on the wallet's side that was for two things.
    let both = format!(
        "{}{}{}",
        payment("PAY-1", "EUR", "-9,20"),
        conversion("CNV-1", "USD", "5,00", "PAY-1"),
        conversion("CNV-2", "GBP", "4,00", "PAY-1"),
    );
    assert_eq!(after(&both), unsettled(-920, "EUR"));
}

#[test]
fn a_conversion_whose_payment_is_not_in_the_file_is_an_entry_and_counted() {
    let rows = format!(
        "{}{}{}{}",
        conversion("CNV-1", "EUR", "-9,20", "GONE"),
        conversion("CNV-2", "USD", "10,00", ""),
        payment("PAY-1", "EUR", "-1,00"),
        conversion("PAY-1", "USD", "3,00", "PAY-1"),
    );
    let statement = statement(&rows);
    let expected = [
        (money(-920, "EUR"), None, Some(CONVERSION)),
        (money(1000, "USD"), None, Some(CONVERSION)),
        (money(-100, "EUR"), None, Some(PAYMENT)),
        (money(300, "USD"), None, Some(CONVERSION)),
    ];
    assert_eq!(told(&statement), expected);
    assert_eq!(statement.remarks, [Remark::Orphaned { count: 3 }]);
}

#[test]
fn a_conversion_never_belongs_to_another_conversion() {
    let rows = format!(
        "{}{}",
        conversion("CNV-1", "EUR", "-9,20", ""),
        conversion("CNV-2", "USD", "10,00", "CNV-1")
    );
    let statement = statement(&rows);
    assert_eq!(statement.entries.len(), 2);
    assert_eq!(statement.remarks, [Remark::Orphaned { count: 2 }]);
}

#[test]
fn two_payments_under_one_reference_are_neither_settled_by_its_conversions() {
    let rows = format!(
        "{}{}{}{}{}",
        payment("PAY-1", "USD", "-10,00"),
        payment("PAY-1", "USD", "-10,00"),
        conversion("CNV-1", "USD", "10,00", "PAY-1"),
        conversion("CNV-2", "EUR", "-9,20", "PAY-1"),
        payment("", "USD", "-1,00"),
    );
    let read = statement(&rows);
    let plain = (money(-1000, "USD"), None, Some(PAYMENT));
    assert_eq!(told(&read)[..2], [plain, plain]);
    assert_eq!(read.entries.len(), 3);
    assert_eq!(read.remarks, [Remark::Unsettled { lines: vec![2, 3] }]);
    // The conversions are folded into the first, and are no entries.
    let ids = |index: usize| read.entries[index].raw.get("conversion_ids").cloned();
    assert_eq!((ids(0).as_deref(), ids(1)), (Some("CNV-1 CNV-2"), None));
    // Two payments under one reference that nothing converts are plain.
    let twice = format!(
        "{}{}",
        payment("PAY-1", "USD", "-10,00"),
        payment("PAY-1", "USD", "-10,00")
    );
    assert_eq!(statement(&twice).remarks.len(), 0);
}

#[test]
fn a_conversion_leg_that_cannot_be_read_is_left_out_and_listed() {
    let rows = format!(
        "{}{}{}",
        payment("PAY-1", "USD", "-10,00"),
        conversion("CNV-1", "USD", "tien", "PAY-1"),
        conversion("CNV-2", "EURO", "-9,20", "PAY-1"),
    );
    let statement = statement(&rows);
    assert_eq!(
        told(&statement),
        [(money(-1000, "USD"), None, Some(PAYMENT))]
    );
    assert_eq!(
        statement.remarks,
        [Remark::Unreadable { lines: vec![3, 4] }]
    );
}

#[test]
fn a_payment_that_cannot_be_read_is_left_out_with_its_conversions_and_listed() {
    let unreadable = |payment: &str| {
        let rows = format!(
            "{}{payment}{}{}",
            payment_ok(),
            conversion("CNV-1", "EUR", "-9,20", "PAY-1"),
            conversion("CNV-2", "EUR", "x", "GONE"),
        );
        let statement = statement(&rows);
        assert_eq!(statement.entries.len(), 1);
        statement.remarks
    };
    let listed = [Remark::Unreadable { lines: vec![3, 5] }];
    assert_eq!(
        unreadable(&row([
            "31/4/2026",
            "",
            PAYMENT,
            "USD",
            "-10,00",
            "",
            "",
            "PAY-1",
            ""
        ])),
        listed
    );
    assert_eq!(
        unreadable(&row([
            "", "", PAYMENT, "USD", "-10,00", "", "", "PAY-1", ""
        ])),
        listed
    );
    assert_eq!(
        unreadable(&row([
            "4/3/2026", "", PAYMENT, "USD", "-10.00", "", "", "PAY-1", ""
        ])),
        listed
    );
    assert_eq!(
        unreadable(&row([
            "4/3/2026", "", PAYMENT, "USD", "", "", "", "PAY-1", ""
        ])),
        listed
    );
    assert_eq!(
        unreadable(&row([
            "4/3/2026", "", PAYMENT, "", "-10,00", "", "", "PAY-1", ""
        ])),
        listed
    );
}

fn payment_ok() -> String {
    payment("PAY-0", "EUR", "-1,00")
}

#[test]
fn a_file_that_is_not_paypals_is_not_this_format() {
    let other = |text: &str| read(text.as_bytes(), &options());
    assert_eq!(other(""), Err(Error::NotThisFormat));
    assert_eq!(
        other("Date,Amount\n2026-04-03,1.00\n"),
        Err(Error::NotThisFormat)
    );
    assert_eq!(other("RH,2026/04/03,A,B\n"), Err(Error::NotThisFormat));
    let english = "Date,Time,TimeZone,Name,Type,Status,Currency,Gross,Fee,Net,Transaction ID,Reference Txn ID\n";
    assert_eq!(other(english), Err(Error::UnsupportedLanguage));
    let partly = HEADER.replace("\"Tijdzone\",", "");
    assert_eq!(other(&partly), Err(Error::UnsupportedLanguage));
}

#[test]
fn a_header_alone_is_a_statement_of_nothing_and_its_padding_and_mark_do_not_matter() {
    assert_eq!(attempt(""), Ok(vec![Statement::default()]));
    let marked = format!(
        "\u{FEFF}{}\n\n{}",
        HEADER.replace("\"Bruto \"", "\" Bruto\""),
        payment_ok()
    );
    let read = read(marked.as_bytes(), &options()).unwrap();
    assert_eq!(read[0].entries[0].amount, money(-100, "EUR"));
}

#[test]
fn optional_columns_may_be_missing_from_the_file() {
    let text = "Datum,Tijd,Tijdzone,Omschrijving,Valuta,Bruto,Transactiereferentie,Reference Txn ID\n\
                4/3/2026,10:00:00,CET,Bankstorting,EUR,\"50,00\",DEP-1,\n";
    let read = read(text.as_bytes(), &options()).unwrap();
    assert_eq!(
        told(&read[0]),
        [(money(5000, "EUR"), None, Some("Bankstorting"))]
    );
    assert_eq!(read[0].entries[0].counterparty, None);
}

#[test]
fn a_ragged_row_and_the_ceilings_refuse_the_file() {
    let ragged = format!("{}\"4/3/2026\",\"10:00:00\"\n", payment_ok());
    assert_eq!(attempt(&ragged), Err(Error::RaggedRow { line: 3 }));
    let two = format!(
        "{HEADER}\n{}{}",
        payment_ok(),
        row(["4/3/2026", "", "Hold", "EUR", "1,00", "", "", "", ""])
    );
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
    assert_eq!(exact.map(|read| read[0].entries.len()), Ok(1));
    let bytes = with(Ceilings {
        bytes: 10,
        ..Ceilings::default()
    });
    assert_eq!(bytes, Err(Error::TooLarge { limit: 10 }));
    let line = with(Ceilings {
        line: 20,
        ..Ceilings::default()
    });
    assert_eq!(line, Err(Error::LineTooLong { line: 1, limit: 20 }));
}

#[test]
fn bytes_that_are_no_statement_never_panic() {
    let alphabet = b",\"\n-./0123456789 EURSDPAYCNVHold\xE9";
    let base = format!(
        "{HEADER}\n{}{}{}",
        payment("PAY-1", "USD", "-10,00"),
        conversion("CNV-1", "USD", "10,00", "PAY-1"),
        conversion("CNV-2", "EUR", "-9,20", "PAY-1"),
    )
    .into_bytes();
    let mut seed: u32 = 0x9E37_79B9;
    let mut next = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize
    };
    for _ in 0..500 {
        let mut bytes = base.clone();
        for _ in 0..3 {
            let at = HEADER.len() + next() % (bytes.len() - HEADER.len());
            bytes[at] = alphabet[next() % alphabet.len()];
        }
        let _ = read(&bytes, &options());
    }
}

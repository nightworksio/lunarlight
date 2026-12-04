use jiff::civil::Date;

use super::*;
use crate::ceiling::Ceilings;
use crate::model::{Direction, Remark};

const PROFILE: Named<'static> = Named {
    signature: &["Date", "Amount"],
    value_date: Some("Value"),
    description: &["Text", "More"],
    name: Some("Name"),
    account: Some("IBAN"),
    own_account: Some("Own"),
    reference: Some("Ref"),
    kind: Some("Kind"),
    ..Named::PLAIN
};

const HEADER: &str = "Date,Value,Amount,Text,More,Name,IBAN,Own,Ref,Kind";

fn options() -> Options {
    Options::in_year(2026)
}

fn read(profile: &Named<'_>, text: &str) -> Result<Vec<Statement>, Error> {
    profile.read(text.as_bytes(), &options())
}

fn one(profile: &Named<'_>, text: &str) -> Statement {
    let mut read = read(profile, text).unwrap();
    assert_eq!(read.len(), 1);
    read.remove(0)
}

fn entry(profile: &Named<'_>, text: &str) -> Entry {
    let mut statement = one(profile, text);
    assert_eq!(statement.entries.len(), 1);
    statement.entries.remove(0)
}

fn euros(minor: i64) -> Money {
    Money::new(minor, Currency::EUR).unwrap()
}

fn ymd(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).unwrap()
}

#[test]
fn a_row_states_what_its_columns_are_named_for() {
    let text = format!(
        "{HEADER}\n2026-04-03,2026-04-02,-12.50, Contributie   april ,lid 42,De Spade,\
         NL18LUNA0000000002,NL45LUNA0000000001,R-1,Incasso\n"
    );
    let statement = one(&PROFILE, &text);
    let account = statement
        .account
        .as_ref()
        .map(|account| account.number.as_str());
    assert_eq!(account, Some("NL45LUNA0000000001"));
    assert_eq!(
        (statement.opening, statement.closing, statement.period),
        (None, None, None)
    );
    assert_eq!(
        statement.check(),
        Ok(crate::Verdict::Unchecked(crate::Unchecked::NoOpening))
    );
    let entry = &statement.entries[0];
    assert_eq!(
        (entry.booked, entry.value_date),
        (ymd(2026, 4, 3), Some(ymd(2026, 4, 2)))
    );
    assert_eq!(
        (entry.amount, entry.direction, entry.settled),
        (euros(-1250), Direction::Debit, None)
    );
    let counterparty = Counterparty {
        name: Some("De Spade".to_owned()),
        account: Some("NL18LUNA0000000002".to_owned()),
        bic: None,
    };
    assert_eq!(entry.counterparty, Some(counterparty));
    assert_eq!(
        entry.remittance.as_deref(),
        Some("Contributie april / lid 42")
    );
    assert_eq!(entry.bank_reference.as_deref(), Some("R-1"));
    assert_eq!(entry.kind.as_deref(), Some("Incasso"));
    assert_eq!(entry.end_to_end_id, None);
    assert_eq!(entry.raw.len(), 10);
    assert_eq!(
        entry.raw.get("Text").map(String::as_str),
        Some("Contributie   april")
    );
    assert_eq!(entry.raw.get("Amount").map(String::as_str), Some("-12.50"));
}

#[test]
fn a_blank_cell_states_nothing() {
    let entry = entry(&PROFILE, &format!("{HEADER}\n2026-04-03,,1.00,, ,,,,,\n"));
    assert_eq!(
        (entry.value_date, entry.counterparty, entry.remittance),
        (None, None, None)
    );
    assert_eq!((entry.bank_reference, entry.kind), (None, None));
    let keys: Vec<&str> = entry.raw.keys().map(String::as_str).collect();
    assert_eq!(keys, ["Amount", "Date"]);
    let statement = one(&PROFILE, &format!("{HEADER}\n2026-04-03,,1.00,,,,,,,\n"));
    assert_eq!(statement.account, None);
}

#[test]
fn headers_are_matched_without_regard_to_case_spaces_or_order() {
    let profile = Named {
        signature: &["Booking  Date"],
        date: "booking date",
        ..Named::PLAIN
    };
    let text = "\u{FEFF}AMOUNT , BookingDate,Other\n\n1.00,2026-04-03,x\n , ,\n";
    let entry = entry(&profile, text);
    assert_eq!((entry.booked, entry.amount), (ymd(2026, 4, 3), euros(100)));
    let keys: Vec<&str> = entry.raw.keys().map(String::as_str).collect();
    assert_eq!(keys, ["AMOUNT", "BookingDate", "Other"]);
}

#[test]
fn a_file_of_several_accounts_is_a_statement_for_each_in_the_order_they_appear() {
    let text = format!(
        "{HEADER}\n2026-04-01,,1.00,,,,,B,,\n2026-04-02,,2.00,,,,,A,,\n\
         2026-04-03,,4.00,,,,,B,,\n2026-04-04,,8.00,,,,,,,\n"
    );
    let read = read(&PROFILE, &text).unwrap();
    let accounts: Vec<Option<&str>> = read
        .iter()
        .map(|one| one.account.as_ref().map(|own| own.number.as_str()))
        .collect();
    assert_eq!(accounts, [Some("B"), Some("A"), None]);
    let moved = |statement: &Statement| -> Vec<i64> {
        statement
            .entries
            .iter()
            .map(|entry| entry.amount.minor())
            .collect()
    };
    assert_eq!(
        (moved(&read[0]), moved(&read[1]), moved(&read[2])),
        (vec![100, 400], vec![200], vec![800])
    );
}

#[test]
fn a_header_alone_is_a_file_of_no_statements() {
    assert_eq!(read(&PROFILE, HEADER), Ok(Vec::new()));
}

#[test]
fn a_file_without_the_signature_is_not_this_format() {
    assert_eq!(read(&PROFILE, ""), Err(Error::NotThisFormat));
    assert_eq!(read(&PROFILE, "\n \n"), Err(Error::NotThisFormat));
    assert_eq!(read(&PROFILE, "Date,Bedrag\n"), Err(Error::NotThisFormat));
    assert_eq!(read(&PROFILE, "Amount,Datum\n"), Err(Error::NotThisFormat));
}

#[test]
fn a_header_without_a_column_the_profile_names_is_refused_by_that_name() {
    let missing = |header: &str| match read(&PROFILE, header) {
        Err(Error::MissingColumn { name }) => name,
        other => panic!("{other:?}"),
    };
    let without = |column: &str| {
        let kept: Vec<&str> = HEADER.split(',').filter(|name| *name != column).collect();
        missing(&kept.join(","))
    };
    for column in [
        "Value", "Text", "More", "Name", "IBAN", "Own", "Ref", "Kind",
    ] {
        assert_eq!(without(column), column);
    }
    let named = |profile: Named<'_>| match read(&profile, "Date,Amount\n") {
        Err(Error::MissingColumn { name }) => name,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        named(Named {
            date: "Day",
            ..Named::PLAIN
        }),
        "Day"
    );
    assert_eq!(
        named(Named {
            amounts: Amounts::Signed("Sum"),
            ..Named::PLAIN
        }),
        "Sum"
    );
    let sides = |debit, credit| Named {
        amounts: Amounts::DebitCredit { debit, credit },
        ..Named::PLAIN
    };
    assert_eq!(named(sides("Out", "Amount")), "Out");
    assert_eq!(named(sides("Amount", "In")), "In");
    let pointed = |amount, indicator| Named {
        amounts: Amounts::Indicated {
            amount,
            indicator,
            debit: "D",
            credit: None,
        },
        ..Named::PLAIN
    };
    assert_eq!(named(pointed("Sum", "Date")), "Sum");
    assert_eq!(named(pointed("Amount", "Way")), "Way");
    assert_eq!(
        named(Named {
            currency: Denomination::Column("Ccy"),
            ..Named::PLAIN
        }),
        "Ccy"
    );
    assert_eq!(
        named(Named {
            fee: Some("Fee"),
            ..Named::PLAIN
        }),
        "Fee"
    );
    assert_eq!(
        named(Named {
            state: Some(("State", &[])),
            ..Named::PLAIN
        }),
        "State"
    );
}

#[test]
fn a_header_that_names_a_column_twice_is_refused() {
    assert_eq!(
        read(&Named::PLAIN, "Date,Amount,date\n"),
        Err(Error::DuplicateColumn)
    );
    assert_eq!(
        read(&Named::PLAIN, "Date,Amount,Other,OTHER\n"),
        Err(Error::DuplicateColumn)
    );
    // Columns nobody named are not one column named twice.
    assert_eq!(read(&Named::PLAIN, "Date,Amount,, \n"), Ok(Vec::new()));
}

#[test]
fn a_row_that_is_not_as_wide_as_the_header_is_refused() {
    let short = "Date,Amount\n2026-04-03,1.00\n2026-04-04\n";
    assert_eq!(
        read(&Named::PLAIN, short),
        Err(Error::RaggedRow { line: 3 })
    );
    let long = "Date,Amount\n\n2026-04-03,1,000.00\n";
    assert_eq!(read(&Named::PLAIN, long), Err(Error::RaggedRow { line: 3 }));
}

#[test]
fn a_day_is_read_in_the_profiles_pattern_and_has_to_be_there() {
    let dutch = Named {
        date_pattern: "DD-MM-YYYY",
        value_date: Some("Value"),
        ..Named::PLAIN
    };
    let head = "Date,Value,Amount";
    let entry = entry(&dutch, &format!("{head}\n03-04-2026, 02-04-2026 ,1.00\n"));
    assert_eq!(
        (entry.booked, entry.value_date),
        (ymd(2026, 4, 3), Some(ymd(2026, 4, 2)))
    );
    let refused = |row: &str| read(&dutch, &format!("{head}\n{row}\n")).unwrap_err();
    assert_eq!(refused(" ,02-04-2026,1.00"), Error::NoDate { line: 2 });
    assert_eq!(refused("2026-04-03,,1.00"), Error::BadDate { line: 2 });
    assert_eq!(
        refused("03-04-2026,31-04-2026,1.00"),
        Error::BadDate { line: 2 }
    );
}

#[test]
fn a_signed_amount_is_read_with_the_profiles_decimal() {
    let comma = Named {
        decimal: ',',
        ..Named::PLAIN
    };
    let amount = |profile: &Named<'_>, cell: &str| {
        read(profile, &format!("Date,Amount\n2026-04-03,\"{cell}\"\n"))
            .map(|read| read[0].entries[0].amount.minor())
    };
    assert_eq!(amount(&comma, "-1.234,56"), Ok(-123_456));
    assert_eq!(amount(&Named::PLAIN, "-1,234.56"), Ok(-123_456));
    assert_eq!(amount(&Named::PLAIN, "12"), Ok(1200));
    assert_eq!(amount(&Named::PLAIN, ""), Err(Error::BadAmount { line: 2 }));
    assert_eq!(
        amount(&Named::PLAIN, "twaalf"),
        Err(Error::BadAmount { line: 2 })
    );
    let huge = amount(&Named::PLAIN, "99999999999999999");
    assert_eq!(huge, Err(Error::AmountOutOfRange { line: 2 }));
}

#[test]
fn a_debit_and_a_credit_column_give_one_signed_amount() {
    let profile = Named {
        amounts: Amounts::DebitCredit {
            debit: "Out",
            credit: "In",
        },
        ..Named::PLAIN
    };
    let amount = |out: &str, into: &str| {
        read(&profile, &format!("Date,Out,In\n2026-04-03,{out},{into}\n")).map(|read| {
            let entry = &read[0].entries[0];
            (entry.amount.minor(), entry.direction)
        })
    };
    assert_eq!(amount("12.50", ""), Ok((-1250, Direction::Debit)));
    assert_eq!(amount("", "12.50"), Ok((1250, Direction::Credit)));
    assert_eq!(amount("-12.50", "0.00"), Ok((-1250, Direction::Debit)));
    assert_eq!(amount("0.00", "-12.50"), Ok((1250, Direction::Credit)));
    assert_eq!(amount("0.00", ""), Ok((0, Direction::Credit)));
    assert_eq!(amount("", ""), Err(Error::BadAmount { line: 2 }));
    assert_eq!(amount("1.00", "2.00"), Err(Error::BadAmount { line: 2 }));
    assert_eq!(amount("x", ""), Err(Error::BadAmount { line: 2 }));
    assert_eq!(amount("", "x"), Err(Error::BadAmount { line: 2 }));
}

#[test]
fn an_indicator_column_says_which_way_an_amount_went() {
    let pointed = |credit| Named {
        amounts: Amounts::Indicated {
            amount: "Amount",
            indicator: "Way",
            debit: "Af",
            credit,
        },
        ..Named::PLAIN
    };
    let amount = |profile: Named<'_>, cell: &str, way: &str| {
        read(
            &profile,
            &format!("Date,Amount,Way\n2026-04-03,{cell},{way}\n"),
        )
        .map(|read| {
            let entry = &read[0].entries[0];
            (entry.amount.minor(), entry.direction)
        })
    };
    let strict = pointed(Some("Bij"));
    assert_eq!(amount(strict, "12.50", "Af"), Ok((-1250, Direction::Debit)));
    assert_eq!(
        amount(strict, "-12.50", " af "),
        Ok((-1250, Direction::Debit))
    );
    assert_eq!(
        amount(strict, "12.50", "BIJ"),
        Ok((1250, Direction::Credit))
    );
    assert_eq!(
        amount(strict, "-12.50", "Bij"),
        Ok((1250, Direction::Credit))
    );
    assert_eq!(
        amount(strict, "12.50", ""),
        Err(Error::BadDirection { line: 2 })
    );
    assert_eq!(
        amount(strict, "12.50", "Erbij"),
        Err(Error::BadDirection { line: 2 })
    );
    assert_eq!(amount(strict, "x", "Af"), Err(Error::BadAmount { line: 2 }));
    let loose = pointed(None);
    assert_eq!(
        amount(loose, "12.50", "anything"),
        Ok((1250, Direction::Credit))
    );
    assert_eq!(amount(loose, "12.50", "AF"), Ok((-1250, Direction::Debit)));
}

#[test]
fn a_currency_column_names_the_currency_of_each_row() {
    let profile = Named {
        currency: Denomination::Column("Ccy"),
        ..Named::PLAIN
    };
    let amount = |cell: &str, currency: &str| {
        read(
            &profile,
            &format!("Date,Amount,Ccy\n2026-04-03,{cell},{currency}\n"),
        )
        .map(|read| read[0].entries[0].amount)
    };
    assert_eq!(
        amount("1200", " jpy "),
        Ok(Money::new(1200, Currency::new("JPY").unwrap()).unwrap())
    );
    assert_eq!(amount("12.00", "EUR"), Ok(euros(1200)));
    assert_eq!(amount("12.00", ""), Err(Error::BadCurrency { line: 2 }));
    assert_eq!(amount("12.00", "EURO"), Err(Error::BadCurrency { line: 2 }));
}

#[test]
fn a_fee_is_what_the_account_moved_by_on_top_of_the_amount() {
    let profile = Named {
        fee: Some("Fee"),
        ..Named::PLAIN
    };
    let moved = |cell: &str, fee: &str| {
        read(
            &profile,
            &format!("Date,Amount,Fee\n2026-04-03,{cell},{fee}\n"),
        )
        .map(|read| {
            let entry = &read[0].entries[0];
            (
                entry.amount.minor(),
                entry.settled.map(Money::minor),
                entry.moved().minor(),
            )
        })
    };
    assert_eq!(moved("-10.00", "0.50"), Ok((-1000, Some(-1050), -1050)));
    assert_eq!(moved("10.00", "0.50"), Ok((1000, Some(950), 950)));
    assert_eq!(moved("10.00", "0.00"), Ok((1000, None, 1000)));
    assert_eq!(moved("10.00", ""), Ok((1000, None, 1000)));
    assert_eq!(moved("10.00", "gratis"), Err(Error::BadAmount { line: 2 }));
    let most = "9999999999999.99";
    assert_eq!(
        moved(&format!("-{most}"), "0.01"),
        Err(Error::AmountOutOfRange { line: 2 })
    );
}

#[test]
fn a_row_in_a_state_that_is_not_booked_is_left_out_and_counted() {
    let profile = Named {
        state: Some(("State", &["COMPLETED", "SETTLED"])),
        own_account: Some("Own"),
        ..Named::PLAIN
    };
    let text = "Date,Amount,State,Own\n2026-04-01,1.00,COMPLETED,A\n,x,PENDING,A\n\
                2026-04-02,2.00,,A\n2026-04-03,4.00,SETTLED,A\n2026-04-04,8.00,completed,B\n";
    let read = read(&profile, text).unwrap();
    let moved: Vec<i64> = read[0]
        .entries
        .iter()
        .map(|entry| entry.amount.minor())
        .collect();
    assert_eq!(moved, [100, 200, 400]);
    assert_eq!(read[0].remarks, [Remark::NotBooked { count: 1 }]);
    assert_eq!(read[1].entries.len(), 0);
    assert_eq!(read[1].remarks, [Remark::NotBooked { count: 1 }]);
}

#[test]
fn the_ceilings_are_held() {
    let text = "Date,Amount\n2026-04-01,1.00\n2026-04-02,2.00\n";
    let with = |ceilings: Ceilings| {
        Named::PLAIN.read(
            text.as_bytes(),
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
        bytes: 10,
        ..Ceilings::default()
    });
    assert_eq!(bytes, Err(Error::TooLarge { limit: 10 }));
    let lines = with(Ceilings {
        lines: 2,
        ..Ceilings::default()
    });
    assert_eq!(lines, Err(Error::TooManyLines { limit: 2 }));
}

#[test]
fn a_file_in_windows_1252_keeps_its_names_as_text() {
    let profile = Named {
        name: Some("Name"),
        ..Named::PLAIN
    };
    let bytes = b"Date,Amount,Name\n2026-04-01,1.00,Caf\xE9 De Pauw\n";
    let read = profile.read(bytes, &options()).unwrap();
    let counterparty = read[0].entries[0].counterparty.clone().unwrap();
    assert_eq!(counterparty.name.as_deref(), Some("Café De Pauw"));
}

#[test]
fn bytes_that_are_no_statement_never_panic() {
    let alphabet = b",\"\n-.0123456789 abDateAmount\xE9;";
    let mut seed: u32 = 0x9E37_79B9;
    for _ in 0..500 {
        let mut bytes = b"Date,Amount,Own\n".to_vec();
        for _ in 0..40 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            bytes.push(alphabet[(seed >> 16) as usize % alphabet.len()]);
        }
        let profile = Named {
            own_account: Some("Own"),
            ..Named::PLAIN
        };
        let _ = profile.read(&bytes, &options());
    }
}

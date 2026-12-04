use jiff::civil::Date;

use super::*;
use crate::ceiling::Ceilings;
use crate::money::Money;

const PROFILE: Positional<'static> = Positional {
    delimiter: ';',
    header: &["Day", "Own"],
    widths: &[8, 9],
    date_pattern: "DD-MM-YYYY",
    booked: 0,
    value_date: Some(5),
    own_account: Some(1),
    account: Some(2),
    name: Some(3),
    currency: Some(6),
    fallback: Currency::EUR,
    amount: 4,
    decimal: '.',
    reference: Some(7),
    description: &[8, 3],
    wrapper: Some('\''),
};

fn options() -> Options {
    Options::in_year(2026)
}

fn read(profile: &Positional<'_>, text: &str) -> Result<Vec<Statement>, Error> {
    profile.read(text.as_bytes(), &options())
}

fn entry(profile: &Positional<'_>, text: &str) -> Entry {
    let mut read = read(profile, text).unwrap();
    assert_eq!((read.len(), read[0].entries.len()), (1, 1));
    read.remove(0).entries.remove(0)
}

fn ymd(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).unwrap()
}

#[test]
fn a_row_states_what_its_places_are_named_for() {
    let text = "03-04-2026;NL45LUNA0000000001;NL18LUNA0000000002; De Spade ;-12.50;02-04-2026;\
                EUR;R-1;'Contributie   april'\n";
    let statements = read(&PROFILE, text).unwrap();
    let account = statements[0]
        .account
        .as_ref()
        .map(|account| account.number.as_str());
    assert_eq!(account, Some("NL45LUNA0000000001"));
    let entry = &statements[0].entries[0];
    assert_eq!(
        (entry.booked, entry.value_date),
        (ymd(2026, 4, 3), Some(ymd(2026, 4, 2)))
    );
    assert_eq!(entry.amount, Money::new(-1250, Currency::EUR).unwrap());
    let counterparty = Counterparty {
        name: Some("De Spade".to_owned()),
        account: Some("NL18LUNA0000000002".to_owned()),
        bic: None,
    };
    assert_eq!(entry.counterparty, Some(counterparty));
    assert_eq!(
        entry.remittance.as_deref(),
        Some("Contributie april / De Spade")
    );
    assert_eq!(entry.bank_reference.as_deref(), Some("R-1"));
    assert_eq!(entry.raw.len(), 9);
    assert_eq!(
        entry.raw.get("column_00").map(String::as_str),
        Some("03-04-2026")
    );
    assert_eq!(
        entry.raw.get("column_08").map(String::as_str),
        Some("'Contributie   april'")
    );
}

#[test]
fn a_blank_cell_states_nothing_and_a_row_without_a_currency_is_in_the_fallback() {
    let entry = entry(&PROFILE, "03-04-2026;;;;1200.00;;;\n");
    assert_eq!(
        (entry.value_date, entry.counterparty, entry.remittance),
        (None, None, None)
    );
    assert_eq!(entry.bank_reference, None);
    assert_eq!(entry.amount, Money::new(120_000, Currency::EUR).unwrap());
    let keys: Vec<&str> = entry.raw.keys().map(String::as_str).collect();
    assert_eq!(keys, ["column_00", "column_04"]);
    let yen = entry_in_yen();
    assert_eq!(
        yen,
        Money::new(1200, Currency::new("JPY").unwrap()).unwrap()
    );
}

fn entry_in_yen() -> Money {
    entry(&PROFILE, "03-04-2026;;;;1200;;jpy;\n").amount
}

#[test]
fn a_profile_that_names_no_optional_place_reads_the_day_and_the_amount() {
    let bare = Positional {
        header: &[],
        widths: &[2],
        value_date: None,
        own_account: None,
        account: None,
        name: None,
        currency: None,
        reference: None,
        description: &[],
        wrapper: None,
        amount: 1,
        ..PROFILE
    };
    let entry = entry(&bare, "03-04-2026;-1.00\n");
    assert_eq!(
        (entry.booked, entry.amount.minor()),
        (ymd(2026, 4, 3), -100)
    );
    assert_eq!(
        read(&bare, "Day;Own\n03-04-2026;-1.00\n"),
        Err(Error::BadDate { line: 1 })
    );
}

#[test]
fn a_description_is_unwrapped_only_of_a_wrapper_on_both_sides() {
    let described =
        |cell: &str| entry(&PROFILE, &format!("03-04-2026;;;;1.00;;;;{cell}\n")).remittance;
    assert_eq!(described(" 'Huur april' ").as_deref(), Some("Huur april"));
    assert_eq!(described("'t Hoekje").as_deref(), Some("'t Hoekje"));
    assert_eq!(described("Huur'").as_deref(), Some("Huur'"));
    assert_eq!(described("''"), None);
    assert_eq!(described("'"), Some("'".to_owned()));
    assert_eq!(
        described("\"regel een\nregel twee\"").as_deref(),
        Some("regel een regel twee")
    );
    let plain = Positional {
        wrapper: None,
        ..PROFILE
    };
    let kept = entry(&plain, "03-04-2026;;;;1.00;;;;'Huur'\n").remittance;
    assert_eq!(kept.as_deref(), Some("'Huur'"));
}

#[test]
fn the_header_row_some_versions_open_with_is_stepped_over() {
    let headed = "\n Day ;Own;whatever\n03-04-2026;A;;;1.00;;;\n";
    assert_eq!(entry(&PROFILE, headed).amount.minor(), 100);
    assert_eq!(read(&PROFILE, "Day;Own;x\n"), Ok(Vec::new()));
    assert_eq!(
        read(&PROFILE, "Day;Other;;;;;;\n"),
        Err(Error::BadDate { line: 1 })
    );
    assert_eq!(read(&PROFILE, "Day\n"), Err(Error::NotThisFormat));
}

#[test]
fn a_file_whose_first_row_has_another_width_is_not_this_format() {
    assert_eq!(read(&PROFILE, ""), Err(Error::NotThisFormat));
    assert_eq!(
        read(&PROFILE, "Date,Amount\n2026-04-03,1.00\n"),
        Err(Error::NotThisFormat)
    );
    assert_eq!(
        read(&PROFILE, "03-04-2026;;;;1.00;;\n"),
        Err(Error::NotThisFormat)
    );
    assert_eq!(
        read(&PROFILE, "Day;Own\n03-04-2026;;;;1.00;;\n"),
        Err(Error::NotThisFormat)
    );
    assert_eq!(
        read(&PROFILE, "03-04-2026;;;;1.00;;;;;\n"),
        Err(Error::NotThisFormat)
    );
}

#[test]
fn a_later_row_of_another_width_is_refused() {
    let text = "03-04-2026;;;;1.00;;;\n04-04-2026;;;;1.00;;;;\n05-04-2026;;;;1.00;;\n";
    assert_eq!(read(&PROFILE, text), Err(Error::RaggedRow { line: 3 }));
}

#[test]
fn a_cell_that_cannot_be_read_refuses_the_file_with_its_line() {
    let refused =
        |row: &str| read(&PROFILE, &format!("03-04-2026;;;;1.00;;;\n{row}\n")).unwrap_err();
    assert_eq!(refused(";;;;1.00;;;"), Error::NoDate { line: 2 });
    assert_eq!(refused("2026-04-03;;;;1.00;;;"), Error::BadDate { line: 2 });
    assert_eq!(
        refused("03-04-2026;;;;1.00;31-04-2026;;"),
        Error::BadDate { line: 2 }
    );
    assert_eq!(
        refused("03-04-2026;;;;1,00;;;"),
        Error::BadAmount { line: 2 }
    );
    assert_eq!(
        refused("03-04-2026;;;;1.0;;;"),
        Error::BadAmount { line: 2 }
    );
    assert_eq!(refused("03-04-2026;;;;;;;"), Error::BadAmount { line: 2 });
    assert_eq!(
        refused("03-04-2026;;;;1.00;;EURO;"),
        Error::BadCurrency { line: 2 }
    );
    let huge = refused("03-04-2026;;;;99999999999999999.00;;;");
    assert_eq!(huge, Error::AmountOutOfRange { line: 2 });
}

#[test]
fn a_file_of_several_accounts_is_a_statement_for_each() {
    let text = "03-04-2026;B;;;1.00;;;\n03-04-2026;A;;;2.00;;;\n04-04-2026;B;;;4.00;;;\n";
    let read = read(&PROFILE, text).unwrap();
    let sizes: Vec<usize> = read
        .iter()
        .map(|statement| statement.entries.len())
        .collect();
    assert_eq!(sizes, [2, 1]);
    assert_eq!(read[0].remarks.len(), 0);
}

#[test]
fn the_ceilings_are_held() {
    let text = "03-04-2026;;;;1.00;;;\n04-04-2026;;;;2.00;;;\n";
    let with = |ceilings: Ceilings| {
        PROFILE.read(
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
    let line = with(Ceilings {
        line: 10,
        ..Ceilings::default()
    });
    assert_eq!(line, Err(Error::LineTooLong { line: 1, limit: 10 }));
}

#[test]
fn bytes_that_are_no_statement_never_panic() {
    let alphabet = b";'\"\n-.0123456789 EURab\xE9";
    let mut seed: u32 = 0x9E37_79B9;
    for _ in 0..500 {
        let mut bytes = b"03-04-2026;A;;;1.00;;;\n".to_vec();
        for _ in 0..40 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            bytes.push(alphabet[(seed >> 16) as usize % alphabet.len()]);
        }
        let _ = PROFILE.read(&bytes, &options());
    }
}

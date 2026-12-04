use jiff::civil::Date;

use super::*;
use crate::ceiling::Ceilings;
use crate::money::Money;

const ACCOUNT: &str = "NL45LUNA0000000001";
const OTHER: &str = "NL18LUNA0000000002";

fn options() -> Options {
    Options::in_year(2026)
}

fn statements(text: &str) -> Vec<Statement> {
    read(text.as_bytes(), &options()).unwrap()
}

fn one(text: &str) -> Statement {
    let mut read = statements(text);
    assert_eq!(read.len(), 1);
    read.remove(0)
}

fn refusal(text: &str) -> Error {
    read(text.as_bytes(), &options()).unwrap_err()
}

fn euros(minor: i64) -> Money {
    Money::new(minor, Currency::EUR).unwrap()
}

fn ymd(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).unwrap()
}

fn moves(statement: &Statement) -> Vec<i64> {
    statement
        .entries
        .iter()
        .map(|entry| entry.amount.minor())
        .collect()
}

const SIMPLE: &str = "\
:20:STATEMENT-1
:25:NL45LUNA0000000001
:28C:00012/00001
:60F:C260401EUR1000,00
:61:2604020403D12,50NDDTINCASSO-7//BANK-1
:86:005?20SVWZ+Contributie april?21+EREF+LID-0042?31NL18LUNA0000000002?32Tuinvereniging De Spade
:61:260405C250,00NTRFNONREF
more about it
:86:Vrije tekst
:62F:C260405EUR1237,50
-
";

#[test]
fn a_statement_states_its_account_balances_period_and_entries() {
    let statement = one(SIMPLE);
    assert_eq!(
        statement.account,
        Some(Account {
            number: ACCOUNT.to_owned(),
            currency: None
        })
    );
    assert_eq!(statement.id.as_deref(), Some("STATEMENT-1"));
    assert_eq!(statement.sequence.as_deref(), Some("00012/00001"));
    let opening = Balance {
        amount: euros(100_000),
        date: ymd(2026, 4, 1),
    };
    let closing = Balance {
        amount: euros(123_750),
        date: ymd(2026, 4, 5),
    };
    assert_eq!(statement.opening, Some(opening));
    assert_eq!(statement.closing, Some(closing));
    assert_eq!(
        statement.period,
        Some(Period {
            from: ymd(2026, 4, 1),
            to: ymd(2026, 4, 5)
        })
    );
    assert_eq!(moves(&statement), [-1250, 25_000]);
    assert_eq!(statement.remarks.len(), 0);
    assert_eq!(statement.check(), Ok(crate::Verdict::Balanced));
}

#[test]
fn an_entry_is_booked_on_its_entry_date_and_carries_what_both_fields_state() {
    let statement = one(SIMPLE);
    let entry = &statement.entries[0];
    assert_eq!(entry.booked, ymd(2026, 4, 3));
    assert_eq!(entry.value_date, Some(ymd(2026, 4, 2)));
    assert_eq!(entry.amount, euros(-1250));
    assert_eq!(entry.direction, crate::Direction::Debit);
    assert_eq!(entry.settled, None);
    assert_eq!(
        entry.counterparty,
        Some(Counterparty {
            name: Some("Tuinvereniging De Spade".to_owned()),
            account: Some(OTHER.to_owned()),
            bic: None,
        })
    );
    assert_eq!(entry.remittance.as_deref(), Some("Contributie april"));
    assert_eq!(entry.end_to_end_id.as_deref(), Some("LID-0042"));
    assert_eq!(entry.bank_reference.as_deref(), Some("BANK-1"));
    assert_eq!(entry.kind.as_deref(), Some("NDDT"));
    let raw: Vec<(&str, &str)> = entry
        .raw
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    assert_eq!(
        raw,
        [
            ("EREF", "LID-0042"),
            ("SVWZ", "Contributie april"),
            ("customer_reference", "INCASSO-7"),
            ("gvc", "005"),
            (
                "narrative",
                "005?20SVWZ+Contributie april?21+EREF+LID-0042?31NL18LUNA0000000002?32Tuinvereniging De Spade"
            ),
            ("status", "D"),
        ]
    );
}

#[test]
fn an_entry_without_an_entry_date_is_booked_on_its_value_date() {
    let statement = one(SIMPLE);
    let entry = &statement.entries[1];
    assert_eq!(entry.booked, ymd(2026, 4, 5));
    assert_eq!(entry.value_date, Some(ymd(2026, 4, 5)));
    assert_eq!(entry.remittance.as_deref(), Some("Vrije tekst"));
    assert_eq!(entry.counterparty, None);
    assert_eq!(
        entry.raw.get("supplementary").map(String::as_str),
        Some("more about it")
    );
}

#[test]
fn a_placeholder_for_no_reference_is_not_a_reference() {
    let lines = [
        (
            ":61:260405C1,00NTRFNONREF\n:86:100?20EREF+NOTPROVIDED",
            None,
        ),
        (
            ":61:260405C1,00NTRFnonref\n:86:100?20EREF+notprovided",
            None,
        ),
        (
            ":61:260405C1,00NTRFMINE\n:86:100?20EREF+NOTPROVIDED",
            Some("MINE"),
        ),
        (
            ":61:260405C1,00NTRFMINE\n:86:100?20EREF+THEIRS",
            Some("THEIRS"),
        ),
        (":61:260405C1,00NTRFMINE", Some("MINE")),
        (":61:260405C1,00NTRF", None),
    ];
    for (entry, expected) in lines {
        let text = format!(":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR0,00\n{entry}\n");
        assert_eq!(
            one(&text).entries[0].end_to_end_id.as_deref(),
            expected,
            "{entry}"
        );
    }
}

#[test]
fn the_bic_keyword_is_the_counterpartys_bank() {
    let text = format!(
        ":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR0,00\n:61:260405C1,00NTRFX\n:86:100?20BIC LUNANL2A"
    );
    let statement = one(&text);
    let counterparty = statement.entries[0].counterparty.clone().unwrap();
    assert_eq!(counterparty.bic.as_deref(), Some("LUNANL2A"));
    assert_eq!((counterparty.name, counterparty.account), (None, None));
}

#[test]
fn an_entry_whose_narrative_never_came_is_filed_when_the_next_field_arrives() {
    let text = format!(
        ":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR0,00\n\
         :61:260402C1,00NTRFA\n:61:260403C2,00NTRFB\n:86:for B\n:61:260404C4,00NTRFC\n\
         :62F:C260404EUR7,00\n:86:about the statement\n"
    );
    let statement = one(&text);
    assert_eq!(moves(&statement), [100, 200, 400]);
    let told: Vec<Option<&str>> = statement
        .entries
        .iter()
        .map(|entry| entry.remittance.as_deref())
        .collect();
    assert_eq!(told, [None, Some("for B"), None]);
    assert_eq!(statement.entries[0].raw.get("narrative"), None);
}

#[test]
fn the_last_entry_is_filed_at_the_end_of_a_file_that_never_closes() {
    let text = format!(":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR0,00\n:61:260402C1,00NTRFA");
    let statement = one(&text);
    assert_eq!(moves(&statement), [100]);
    assert_eq!(statement.closing, None);
    assert_eq!(statement.period, None);
}

#[test]
fn a_narrative_that_follows_no_entry_belongs_to_none() {
    let text = format!(":20:S\n:86:stray\n:25:{ACCOUNT}\n:60F:C260401EUR0,00\n:86:stray");
    assert_eq!(one(&text).entries.len(), 0);
}

#[test]
fn a_field_the_reader_has_no_use_for_is_stepped_over() {
    let text = format!(
        ":20:S\n:21:RELATED\n:25:{ACCOUNT}\n:60F:C260401EUR0,00\n:61:260402C1,00NTRFA\n\
         :62F:C260402EUR1,00\n:64:C260402EUR1,00\n:65:C260403EUR1,00\n"
    );
    let statement = one(&text);
    assert_eq!(moves(&statement), [100]);
    assert_eq!(
        statement.closing.map(|closing| closing.amount),
        Some(euros(100))
    );
}

#[test]
fn a_paged_statement_is_one_statement_closed_by_its_final_balance() {
    let text = format!(
        ":20:S\n:25:{ACCOUNT}\n:28C:7/1\n:60F:C260401EUR100,00\n:61:260402D10,00NTRFA\n\
         :62M:C260402EUR90,00\n-\n\
         :20:S\n:25:{ACCOUNT}\n:28C:7/2\n:60M:C260402EUR90,00\n:61:260403D5,00NTRFB\n\
         :62F:C260403EUR85,00\n-\n"
    );
    let statement = one(&text);
    assert_eq!(statement.sequence.as_deref(), Some("7/1"));
    assert_eq!(
        statement.opening.map(|opening| opening.amount),
        Some(euros(10_000))
    );
    assert_eq!(
        statement.closing.map(|closing| closing.amount),
        Some(euros(8500))
    );
    assert_eq!(
        statement.period,
        Some(Period {
            from: ymd(2026, 4, 1),
            to: ymd(2026, 4, 3)
        })
    );
    assert_eq!(moves(&statement), [-1000, -500]);
    assert_eq!(statement.check(), Ok(crate::Verdict::Balanced));
}

#[test]
fn each_statement_of_a_file_has_its_own_account_balances_and_entries() {
    let text = format!(
        ":20:FIRST\n:25:{ACCOUNT}\n:28C:1\n:60F:C260401EUR100,00\n:61:260402D10,00NTRFA\n\
         :62F:C260402EUR90,00\n-\n\
         :20:SECOND\n:25:{OTHER}\n:28C:2\n:60F:C260401JPY5000,\n:61:260402C1000,NTRFB\n\
         :86:for B\n:62F:C260402JPY6000,\n-\n"
    );
    let read = statements(&text);
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].id.as_deref(), Some("FIRST"));
    assert_eq!(
        read[0]
            .account
            .as_ref()
            .map(|account| account.number.as_str()),
        Some(ACCOUNT)
    );
    assert_eq!(moves(&read[0]), [-1000]);
    assert_eq!(read[1].id.as_deref(), Some("SECOND"));
    assert_eq!(read[1].sequence.as_deref(), Some("2"));
    assert_eq!(
        read[1]
            .account
            .as_ref()
            .map(|account| account.number.as_str()),
        Some(OTHER)
    );
    let yen = Currency::new("JPY").unwrap();
    assert_eq!(read[1].entries[0].amount, Money::new(1000, yen).unwrap());
    assert_eq!(
        read[1].closing.map(|closing| closing.amount),
        Money::new(6000, yen)
    );
    assert_eq!(read[1].check(), Ok(crate::Verdict::Balanced));
}

#[test]
fn an_entry_left_waiting_is_filed_under_its_own_statement_not_the_next() {
    let text = format!(
        ":20:FIRST\n:25:{ACCOUNT}\n:60F:C260401EUR100,00\n:61:260402D10,00NTRFA\n\
         :20:SECOND\n:25:{OTHER}\n:60F:C260401EUR50,00\n:61:260402C1,00NTRFB\n"
    );
    let read = statements(&text);
    assert_eq!(read.len(), 2);
    assert_eq!(moves(&read[0]), [-1000]);
    assert_eq!(read[0].id.as_deref(), Some("FIRST"));
    assert_eq!(moves(&read[1]), [100]);
    assert_eq!(read[1].id.as_deref(), Some("SECOND"));
    assert_eq!(
        read[1]
            .account
            .as_ref()
            .map(|account| account.number.as_str()),
        Some(OTHER)
    );
}

#[test]
fn another_account_without_a_new_reference_is_still_another_statement() {
    let text = format!(
        ":20:ONLY\n:25:{ACCOUNT}\n:60F:C260401EUR100,00\n:62F:C260401EUR100,00\n\
         :25:{OTHER}\n:60F:C260401EUR50,00\n"
    );
    let read = statements(&text);
    assert_eq!(read.len(), 2);
    assert_eq!(read[1].id.as_deref(), Some("ONLY"));
    assert_eq!(
        read[1].opening.map(|opening| opening.amount),
        Some(euros(5000))
    );
}

#[test]
fn a_closing_balance_that_cannot_be_read_is_missing_and_said_to_be_unreadable() {
    let text = format!(
        ":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR100,00\n:61:260402D10,00NTRFA\n\
         :62M:C260402EUR90,00\n:62F:C260402EUR9O,00\n"
    );
    let statement = one(&text);
    assert_eq!(statement.closing, None);
    assert_eq!(statement.remarks, [Remark::ClosingUnreadable]);
    assert_eq!(statement.period, None);
    assert_eq!(moves(&statement), [-1000]);
    assert_eq!(
        statement.check(),
        Ok(crate::Verdict::Unchecked(crate::Unchecked::NoClosing))
    );
}

#[test]
fn a_final_balance_that_reads_follows_an_intermediate_one_that_did_not() {
    let text = format!(
        ":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR100,00\n:62M:garbage\n:62F:D260402EUR90,00\n"
    );
    let statement = one(&text);
    assert_eq!(
        statement.closing.map(|closing| closing.amount),
        Some(euros(-9000))
    );
    assert_eq!(statement.remarks.len(), 0);
}

#[test]
fn a_balance_is_a_direction_a_day_a_currency_and_an_amount() {
    let read = balance(" D260401EUR1000,5 ", 2026).unwrap();
    assert_eq!(
        read,
        Balance {
            amount: euros(-100_050),
            date: ymd(2026, 4, 1)
        }
    );
    for wrong in [
        "",
        "C",
        "C260401",
        "X260401EUR1,00",
        "C260431EUR1,00",
        "C260401eur1,00",
        "C260401E1R1,00",
        "C260401EUR",
        "C260401EUR1,000",
        "C260401EUR-1,00",
        "é260401EUR1,00",
    ] {
        assert_eq!(balance(wrong, 2026), None, "{wrong}");
    }
}

#[test]
fn an_entry_before_any_account_is_named_is_refused() {
    assert_eq!(
        refusal(":20:S\n:61:260402C1,00NTRFA"),
        Error::NoAccount { line: 2 }
    );
    let after_close = format!(
        ":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR1,00\n:62F:C260401EUR1,00\n:61:260402C1,00NTRFA"
    );
    assert_eq!(refusal(&after_close), Error::NoAccount { line: 5 });
}

#[test]
fn an_entry_before_any_currency_is_stated_is_refused() {
    let missing = format!(":20:S\n:25:{ACCOUNT}\n:61:260402C1,00NTRFA");
    assert_eq!(refusal(&missing), Error::NoCurrency { line: 3 });
    let unreadable = format!(":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR1O,00\n:61:260402C1,00NTRFA");
    assert_eq!(refusal(&unreadable), Error::NoCurrency { line: 4 });
}

#[test]
fn an_opening_balance_that_cannot_be_read_does_not_keep_the_currency_before_it() {
    let text =
        format!(":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR1,00\n:60F:garbage\n:61:260402C1000,NTRFA");
    assert_eq!(refusal(&text), Error::NoCurrency { line: 5 });
}

#[test]
fn a_paged_statement_keeps_its_currency_across_a_reopening_that_cannot_be_read() {
    let text = format!(
        ":20:S\n:25:{ACCOUNT}\n:60F:C260401JPY5000,\n:62M:C260401JPY5000,\n\
         :60M:garbage\n:61:260402C1000,NTRFA\n:60M:C260402EUR1,00\n:61:260402C1,00NTRFB\n"
    );
    let statement = one(&text);
    assert_eq!(
        statement.opening.map(|opening| opening.amount.minor()),
        Some(5000)
    );
    assert_eq!(
        statement.entries[0].amount.currency(),
        Currency::new("JPY").unwrap()
    );
    assert_eq!(statement.entries[1].amount, euros(100));
}

#[test]
fn a_line_that_cannot_be_read_is_refused_with_its_line_number() {
    let head = format!(":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR1,00\n");
    assert_eq!(
        refusal(&format!("{head}:61:garbage")),
        Error::Malformed { line: 4 }
    );
    assert_eq!(
        refusal(&format!("{head}:61:260402C1,234NTRFA")),
        Error::BadAmount { line: 4 }
    );
    assert_eq!(
        refusal(&format!("{head}:61:260231C1,00NTRFA")),
        Error::BadDate { line: 4 }
    );
    assert_eq!(
        refusal(&format!("{head}:61:260402C99999999999999999,00NTRFA")),
        Error::AmountOutOfRange { line: 4 }
    );
}

#[test]
fn a_file_without_a_statement_reference_is_not_mt940() {
    assert_eq!(
        refusal("Datum,Naam,Bedrag\n01-04-2026,Kiosk,-1.00\n"),
        Error::NotThisFormat
    );
    assert_eq!(refusal(""), Error::NotThisFormat);
    assert_eq!(refusal(":25:NL45LUNA0000000001\n"), Error::NotThisFormat);
}

#[test]
fn the_ceilings_are_held() {
    let two = format!(
        ":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR1,00\n:61:260402C1,00NTRFA\n:61:260402C1,00NTRFB\n"
    );
    let entries = Options {
        ceilings: Ceilings {
            entries: 1,
            ..Ceilings::default()
        },
        year: 2026,
    };
    assert_eq!(
        read(two.as_bytes(), &entries),
        Err(Error::TooManyEntries { limit: 1 })
    );
    let exact = Options {
        ceilings: Ceilings {
            entries: 2,
            ..Ceilings::default()
        },
        year: 2026,
    };
    assert_eq!(read(two.as_bytes(), &exact).map(|read| read.len()), Ok(1));
    let bytes = Options {
        ceilings: Ceilings {
            bytes: 10,
            ..Ceilings::default()
        },
        year: 2026,
    };
    assert_eq!(
        read(two.as_bytes(), &bytes),
        Err(Error::TooLarge { limit: 10 })
    );
    let lines = Options {
        ceilings: Ceilings {
            lines: 2,
            ..Ceilings::default()
        },
        year: 2026,
    };
    assert_eq!(
        read(two.as_bytes(), &lines),
        Err(Error::TooManyLines { limit: 2 })
    );
}

#[test]
fn a_file_in_windows_1252_keeps_its_names_as_text() {
    let mut bytes =
        format!(":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR0,00\n:61:260402C1,00NTRFA\n:86:100?32Caf")
            .into_bytes();
    bytes.extend_from_slice(b"\xE9 De Pauw\n");
    let read = read(&bytes, &options()).unwrap();
    let counterparty = read[0].entries[0].counterparty.clone().unwrap();
    assert_eq!(counterparty.name.as_deref(), Some("Café De Pauw"));
}

#[test]
fn bytes_that_are_no_statement_never_panic() {
    let mut seed: u32 = 0x9E37_79B9;
    for _ in 0..400 {
        let mut bytes = b":20:S\n:25:A\n:60F:C260401EUR1,00\n:61:".to_vec();
        for _ in 0..48 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let alphabet = b":0123456789CDR,/?+\n-{}4EURNTF86 \xE9";
            bytes.push(alphabet[(seed >> 16) as usize % alphabet.len()]);
        }
        let _ = read(&bytes, &options());
    }
}

#[test]
fn beside_code_words_the_reference_of_the_entry_line_is_no_end_to_end_reference() {
    let with = |line: &str, narrative: &str| {
        let text = format!(
            ":20:S\n:25:{ACCOUNT}\n:60F:C260401EUR1,00\n:61:260402C1,00{line}\n:86:{narrative}\n-\n"
        );
        one(&text).entries.remove(0)
    };
    // The line names the code word that carries the reference.
    let named = with(
        "NTRFEREF//BANK-1",
        "/EREF/E2E-7//CNTP/NL18LUNA0000000002/LUNANL2A/De Spade///REMI/USTD//April/",
    );
    assert_eq!(named.end_to_end_id.as_deref(), Some("E2E-7"));
    assert_eq!(
        named.raw.get("customer_reference").map(String::as_str),
        Some("EREF")
    );
    let counterparty = named.counterparty.unwrap();
    assert_eq!(counterparty.bic.as_deref(), Some("LUNANL2A"));
    assert_eq!(counterparty.account.as_deref(), Some(OTHER));
    let without = with(
        "NTRFEREF//BANK-1",
        "/CNTP/NL18LUNA0000000002/LUNANL2A/De Spade//",
    );
    assert_eq!(without.end_to_end_id, None);
    // The line names the counterparty's account, or a batch.
    let account = with(&format!("NTRF{OTHER}"), "/trtp/overboeking/remi/april");
    assert_eq!(account.end_to_end_id, None);
    assert_eq!(account.remittance.as_deref(), Some("april"));
    let batch = with("NINCBATCH", "BATCH\n/trtp/europese incasso batch/nrtx/3");
    assert_eq!(batch.end_to_end_id, None);
    // Beside any other narrative the line's reference is the entry's own.
    let plain = with("NTRFE2E-9", "Vrije tekst");
    assert_eq!(plain.end_to_end_id.as_deref(), Some("E2E-9"));
}

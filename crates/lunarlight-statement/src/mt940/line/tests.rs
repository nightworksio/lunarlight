use super::*;

const EUR: Currency = Currency::EUR;

fn ymd(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).unwrap()
}

fn line(content: &str) -> Line {
    parse(content, EUR, 2026).unwrap()
}

#[test]
fn a_credit_line_states_its_dates_amount_type_and_references() {
    let read = line("2602050205C11,67NTRF150034222143//BANKREF-1");
    assert_eq!(read.value, ymd(2026, 2, 5));
    assert_eq!(read.entry, Some(ymd(2026, 2, 5)));
    assert_eq!(read.status, "C");
    assert_eq!(read.amount.minor(), 1167);
    assert_eq!(read.amount.currency(), EUR);
    assert_eq!(read.kind.as_deref(), Some("NTRF"));
    assert_eq!(read.customer.as_deref(), Some("150034222143"));
    assert_eq!(read.bank.as_deref(), Some("BANKREF-1"));
    assert_eq!(read.supplementary, None);
}

#[test]
fn a_debit_takes_money_and_each_reversal_points_the_other_way() {
    assert_eq!(line("260205D3,99NDDTREF").amount.minor(), -399);
    assert_eq!(line("260205D3,99NDDTREF").status, "D");
    assert_eq!(line("260205RC3,99NTRFREF").amount.minor(), -399);
    assert_eq!(line("260205RC3,99NTRFREF").status, "RC");
    assert_eq!(line("260205RD3,99NDDTREF").amount.minor(), 399);
    assert_eq!(line("260205RD3,99NDDTREF").status, "RD");
    assert_eq!(line("260205C0,00NTRFREF").amount.minor(), 0);
}

#[test]
fn a_line_without_an_entry_date_states_none() {
    let read = line("260205C11,67NTRFREF");
    assert_eq!(read.value, ymd(2026, 2, 5));
    assert_eq!(read.entry, None);
}

#[test]
fn an_entry_date_takes_the_year_the_distance_between_the_months_gives() {
    assert_eq!(line("2601310201C1,00NTRFREF").entry, Some(ymd(2026, 2, 1)));
    assert_eq!(
        line("2601021231C1,00NTRFREF").entry,
        Some(ymd(2025, 12, 31))
    );
    assert_eq!(line("2512310102C1,00NTRFREF").entry, Some(ymd(2026, 1, 2)));
}

#[test]
fn a_reference_of_thirty_four_characters_is_read_whole() {
    let long = "SDD9D566CB230FE4317A34CF519EABD504";
    assert_eq!(long.len(), 34);
    let read = line(&format!("2602020202D3,99NDDT{long}"));
    assert_eq!(read.customer.as_deref(), Some(long));
    assert_eq!(
        parse(&format!("2602020202D3,99NDDT{long}X"), EUR, 2026),
        Err(Refusal::Shape)
    );
}

#[test]
fn the_funds_code_between_the_direction_and_the_amount_is_stepped_over() {
    let read = line("260205CR11,67NTRFREF");
    assert_eq!(read.status, "C");
    assert_eq!(read.amount.minor(), 1167);
    assert_eq!(line("260205DR11,67NTRFREF").amount.minor(), -1167);
}

#[test]
fn a_line_states_only_what_it_has() {
    let bare = line("260205C5,");
    assert_eq!(bare.amount.minor(), 500);
    assert_eq!(
        (bare.kind, bare.customer, bare.bank, bare.supplementary),
        (None, None, None, None)
    );
    let no_type = line("260205C5,00ref//bank");
    assert_eq!(no_type.kind, None);
    assert_eq!(no_type.customer.as_deref(), Some("ref"));
    let spaced = line("260205C5,00N 12  //  ");
    assert_eq!(spaced.kind.as_deref(), Some("N 12"));
    assert_eq!(spaced.customer, None);
    assert_eq!(spaced.bank, None);
}

#[test]
fn the_second_line_is_the_supplementary_details() {
    let read = line("  260205C5,00NTRFREF//BANK\nmore about it  ");
    assert_eq!(read.bank.as_deref(), Some("BANK"));
    assert_eq!(read.supplementary.as_deref(), Some("more about it"));
    let slashed = line("260205C5,00NTRFREF//BANK/7");
    assert_eq!(slashed.bank.as_deref(), Some("BANK/7"));
}

#[test]
fn an_amount_is_read_at_the_scale_of_the_statements_currency() {
    let yen = Currency::new("JPY").unwrap();
    assert_eq!(
        parse("260205D1000,NTRFREF", yen, 2026)
            .unwrap()
            .amount
            .minor(),
        -1000
    );
    let dinar = Currency::new("KWD").unwrap();
    assert_eq!(
        parse("260205C1,234NTRFREF", dinar, 2026)
            .unwrap()
            .amount
            .minor(),
        1234
    );
    assert_eq!(
        parse("260205C1,234NTRFREF", EUR, 2026),
        Err(Refusal::Value(Flaw::Amount))
    );
    assert_eq!(
        parse("260205C9999999999999999,00NTRFREF", EUR, 2026),
        Err(Refusal::Value(Flaw::OutOfRange))
    );
}

#[test]
fn a_line_that_is_not_shaped_as_the_field_is_refused() {
    for wrong in [
        "",
        "26020C1,00",
        "260205X1,00NTRFREF",
        "260205C,50NTRFREF",
        "260205CNTRFREF",
        "260205C1,00NTRFREF/x",
        "260205C1,00NTRFREF//12345678901234567",
        "260205C1,00NTRFREF//BANK\none\ntwo",
        "260205C1,00NTRFREF//BANK\n12345678901234567890123456789012345",
        "26020é5C1,00",
    ] {
        assert_eq!(parse(wrong, EUR, 2026), Err(Refusal::Shape), "{wrong}");
    }
}

#[test]
fn a_day_the_calendar_does_not_have_is_refused() {
    assert_eq!(
        parse("260230C1,00NTRFREF", EUR, 2026),
        Err(Refusal::Value(Flaw::Date))
    );
    assert_eq!(
        parse("2602050230C1,00NTRFREF", EUR, 2026),
        Err(Refusal::Value(Flaw::Date))
    );
    assert_eq!(
        parse("2602051301C1,00NTRFREF", EUR, 2026),
        Err(Refusal::Value(Flaw::Date))
    );
}

#[test]
fn a_two_digit_year_is_read_around_the_year_of_the_reading() {
    assert_eq!(
        parse("991231C1,00NTRFREF", EUR, 2026).unwrap().value,
        ymd(1999, 12, 31)
    );
    assert_eq!(
        parse("991231C1,00NTRFREF", EUR, 2060).unwrap().value,
        ymd(2099, 12, 31)
    );
}

#[test]
fn text_that_is_not_ascii_is_counted_in_characters() {
    let read = line("260205C5,00NTRFCafé Zürich//réf\nsupplément");
    assert_eq!(read.customer.as_deref(), Some("Café Zürich"));
    assert_eq!(read.bank.as_deref(), Some("réf"));
    assert_eq!(read.supplementary.as_deref(), Some("supplément"));
}

#[test]
fn four_characters_that_are_not_a_transaction_type_open_the_reference() {
    let read = line("260402C1,00Nabc");
    assert_eq!(read.kind, None);
    assert_eq!(read.customer.as_deref(), Some("Nabc"));
    let read = line("260402C1,00nTRF");
    assert_eq!((read.kind, read.customer.as_deref()), (None, Some("nTRF")));
    let read = line("260402C1,00N1 2REF");
    assert_eq!(
        (read.kind.as_deref(), read.customer.as_deref()),
        (Some("N1 2"), Some("REF"))
    );
}

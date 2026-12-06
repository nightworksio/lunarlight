use super::*;

const EUR: Currency = Currency::EUR;

fn currency(code: &str) -> Currency {
    Currency::new(code).unwrap()
}

fn minor(read: Result<Money, Flaw>) -> i64 {
    read.unwrap().minor()
}

#[test]
fn the_exact_notation_reads_a_signed_figure_at_the_currencys_own_scale() {
    assert_eq!(minor(exact("0.29", '.', EUR)), 29);
    assert_eq!(minor(exact("-1234.56", '.', EUR)), -123_456);
    assert_eq!(minor(exact("+7.00", '.', EUR)), 700);
    assert_eq!(minor(exact("  12.50 ", '.', EUR)), 1250);
    assert_eq!(minor(exact("-1000", '.', currency("JPY"))), -1000);
    assert_eq!(minor(exact("1.234", '.', currency("KWD"))), 1234);
    assert_eq!(exact("1.50", '.', EUR).unwrap().currency(), EUR);
}

#[test]
fn the_exact_notation_refuses_every_other_shape() {
    for wrong in [
        "", "12", "12.5", "12.500", "12,50", "1.234.56", "abc", "12.5a", "--1.00", ".50", "1 .00",
    ] {
        assert_eq!(exact(wrong, '.', EUR), Err(Flaw::Amount), "{wrong}");
    }
    assert_eq!(exact("1000.00", '.', currency("JPY")), Err(Flaw::Amount));
    assert_eq!(exact("1000.", '.', currency("JPY")), Err(Flaw::Amount));
}

#[test]
fn a_figure_is_held_up_to_fifteen_digits_of_minor_units_and_refused_past_them() {
    assert_eq!(
        minor(exact("9999999999999.99", '.', EUR)),
        Money::MOST_MINOR
    );
    assert_eq!(
        minor(exact("-9999999999999.99", '.', EUR)),
        -Money::MOST_MINOR
    );
    assert_eq!(exact("10000000000000.00", '.', EUR), Err(Flaw::OutOfRange));
    assert_eq!(exact("-10000000000000.00", '.', EUR), Err(Flaw::OutOfRange));
    let wide = format!("{}.00", "9".repeat(400));
    assert_eq!(exact(&wide, '.', EUR), Err(Flaw::OutOfRange));
}

#[test]
fn the_paypal_notation_is_a_comma_decimal_with_periods_grouping_thousands() {
    assert_eq!(minor(grouped("0,29", EUR)), 29);
    assert_eq!(minor(grouped("-12,99", EUR)), -1299);
    assert_eq!(minor(grouped("1.234,56", EUR)), 123_456);
    assert_eq!(minor(grouped("-1.234.567,89", EUR)), -123_456_789);
    assert_eq!(minor(grouped("+1.000,00", EUR)), 100_000);
    assert_eq!(minor(grouped("1.000", currency("JPY"))), 1000);
    assert_eq!(minor(grouped("1500", currency("JPY"))), 1500);
}

#[test]
fn the_paypal_notation_refuses_a_period_that_groups_nothing() {
    for wrong in [
        "12.50",
        "1.23,45",
        "1234.567,00",
        "1.234",
        "12,5",
        "12",
        "",
        "1.234,5",
        "--1,00",
        "1,2,3",
    ] {
        assert_eq!(grouped(wrong, EUR), Err(Flaw::Amount), "{wrong}");
    }
}

#[test]
fn the_swift_notation_pads_a_fraction_the_bank_left_short() {
    assert_eq!(minor(swift("1000,00", EUR)), 100_000);
    assert_eq!(minor(swift("11,67", EUR)), 1167);
    assert_eq!(minor(swift("12,5", EUR)), 1250);
    assert_eq!(minor(swift("12,", EUR)), 1200);
    assert_eq!(minor(swift("12", EUR)), 1200);
    assert_eq!(minor(swift("1000,", currency("JPY"))), 1000);
    assert_eq!(minor(swift("1000", currency("JPY"))), 1000);
    assert_eq!(minor(swift("1,234", currency("KWD"))), 1234);
}

#[test]
fn the_swift_notation_refuses_a_fraction_wider_than_the_currency_holds() {
    assert_eq!(swift("12,345", EUR), Err(Flaw::Amount));
    assert_eq!(swift("1000,5", currency("JPY")), Err(Flaw::Amount));
    assert_eq!(swift("1,2,3", EUR), Err(Flaw::Amount));
    assert_eq!(swift(",50", EUR), Err(Flaw::Amount));
    assert_eq!(swift("-1,00", EUR), Err(Flaw::Amount));
    assert_eq!(swift("12.50", EUR), Err(Flaw::Amount));
    assert_eq!(swift("9999999999999999,00", EUR), Err(Flaw::OutOfRange));
}

#[test]
fn the_xml_notation_takes_zeros_past_the_scale_and_nothing_else() {
    assert_eq!(minor(xml("3.99", EUR)), 399);
    assert_eq!(minor(xml("3.9", EUR)), 390);
    assert_eq!(minor(xml("3", EUR)), 300);
    assert_eq!(minor(xml("3.", EUR)), 300);
    assert_eq!(minor(xml(" 3.99000 ", EUR)), 399);
    assert_eq!(minor(xml("1000.00", currency("JPY"))), 1000);
    assert_eq!(xml("3.999", EUR), Err(Flaw::Amount));
    assert_eq!(xml("1000.50", currency("JPY")), Err(Flaw::Amount));
    assert_eq!(xml("-3.99", EUR), Err(Flaw::Amount));
    assert_eq!(xml("3,99", EUR), Err(Flaw::Amount));
    assert_eq!(xml("", EUR), Err(Flaw::Amount));
}

#[test]
fn the_coda_notation_is_twelve_whole_digits_and_three_decimals() {
    assert_eq!(minor(thousandths("000000001234560", EUR)), 123_456);
    assert_eq!(minor(thousandths("000000000000000", EUR)), 0);
    assert_eq!(
        minor(thousandths("000000001234567", currency("KWD"))),
        1_234_567
    );
    assert_eq!(minor(thousandths("000000001234000", currency("JPY"))), 1234);
    assert_eq!(
        minor(thousandths("000000001234560", currency("CLF"))),
        12_345_600
    );
    assert_eq!(thousandths("000000001234567", EUR), Err(Flaw::Amount));
    assert_eq!(thousandths("00000000123456", EUR), Err(Flaw::Amount));
    assert_eq!(thousandths("0000000012345600", EUR), Err(Flaw::Amount));
    assert_eq!(thousandths("00000000123456A", EUR), Err(Flaw::Amount));
    assert_eq!(thousandths("ééééééé", EUR), Err(Flaw::Amount));
    assert_eq!(
        thousandths("999999999999990", currency("CLF")),
        Err(Flaw::OutOfRange)
    );
}

#[test]
fn the_loose_notation_reads_the_profiles_decimal_and_the_other_mark_as_grouping() {
    assert_eq!(minor(loose("-23.45", '.', EUR)), -2345);
    assert_eq!(minor(loose("2500.00", '.', EUR)), 250_000);
    assert_eq!(minor(loose("1,234.56", '.', EUR)), 123_456);
    assert_eq!(minor(loose("1,234", '.', EUR)), 123_400);
    assert_eq!(minor(loose("23,45", ',', EUR)), 2345);
    assert_eq!(minor(loose("2.500,00", ',', EUR)), 250_000);
    assert_eq!(minor(loose("1.234.567,8", ',', EUR)), 123_456_780);
    assert_eq!(minor(loose("12", '.', EUR)), 1200);
    assert_eq!(minor(loose("-1000", '.', currency("JPY"))), -1000);
    assert_eq!(minor(loose("+5.00", '.', EUR)), 500);
}

#[test]
fn the_loose_notation_refuses_a_figure_written_in_the_other_dialect() {
    for wrong in [
        "12,50", "1.234,56", "1,23", "12,3456", "1,2345", ",50", "12.", "", "  ", "abc", "1.2.3",
        "12.5x",
    ] {
        assert_eq!(loose(wrong, '.', EUR), Err(Flaw::Amount), "{wrong}");
    }
    assert_eq!(loose("12.50", ',', EUR), Err(Flaw::Amount));
    assert_eq!(loose("1,234.56", ',', EUR), Err(Flaw::Amount));
}

#[test]
fn the_loose_notation_takes_what_a_spreadsheet_puts_around_a_figure() {
    assert_eq!(minor(loose("(12.50)", '.', EUR)), -1250);
    assert_eq!(minor(loose("( 12.50 )", '.', EUR)), -1250);
    assert_eq!(minor(loose("(-12.50)", '.', EUR)), -1250);
    assert_eq!(minor(loose("\u{2212}12.50", '.', EUR)), -1250);
    assert_eq!(minor(loose("\u{2013}12,50", ',', EUR)), -1250);
    assert_eq!(minor(loose("\u{2014}1.00", '.', EUR)), -100);
    assert_eq!(minor(loose("\u{FE63}1.00", '.', EUR)), -100);
    assert_eq!(minor(loose("\u{FF0D}1.00", '.', EUR)), -100);
    assert_eq!(minor(loose("€ 12.50", '.', EUR)), 1250);
    assert_eq!(minor(loose("-$12.50", '.', EUR)), -1250);
    assert_eq!(minor(loose("£1\u{00A0}234.50", '.', EUR)), 123_450);
    assert_eq!(minor(loose("1\u{202F}234,50", ',', EUR)), 123_450);
    assert_eq!(minor(loose("¥1000", '.', currency("JPY"))), 1000);
    assert_eq!(loose("12.50-", '.', EUR), Err(Flaw::Amount));
    assert_eq!(loose("1-2.50", '.', EUR), Err(Flaw::Amount));
    assert_eq!(loose("--12.50", '.', EUR), Err(Flaw::Amount));
}

#[test]
fn the_loose_notation_rounds_half_up_on_the_digit_after_the_last_minor_unit() {
    assert_eq!(minor(loose("0.994", '.', EUR)), 99);
    assert_eq!(minor(loose("0.995", '.', EUR)), 100);
    assert_eq!(minor(loose("0.999", '.', EUR)), 100);
    assert_eq!(minor(loose("-0.125", '.', EUR)), -13);
    assert_eq!(minor(loose("0.1249", '.', EUR)), 12);
    assert_eq!(minor(loose("1000.4", '.', currency("JPY"))), 1000);
    assert_eq!(minor(loose("1000.5", '.', currency("JPY"))), 1001);
    assert_eq!(
        minor(loose("9999999999999.99", '.', EUR)),
        Money::MOST_MINOR
    );
    assert_eq!(loose("9999999999999.995", '.', EUR), Err(Flaw::OutOfRange));
    assert_eq!(loose("99999999999999.00", '.', EUR), Err(Flaw::OutOfRange));
}

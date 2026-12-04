use super::*;

const EUR: Currency = Currency::EUR;

fn currency(code: &str) -> Currency {
    Currency::new(code).unwrap()
}

fn minor(read: Result<Money, Flaw>) -> i64 {
    read.unwrap().minor()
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

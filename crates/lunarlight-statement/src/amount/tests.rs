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

use std::cmp::Ordering;

use super::*;

fn number(text: &str) -> Decimal {
    Decimal::read(text).unwrap()
}

#[test]
fn a_number_is_written_one_way_however_it_was_spelled() {
    for (one, other) in [
        ("1", "1.0"),
        ("1", "1e0"),
        ("100", "1e2"),
        ("100", "1.00E+2"),
        ("0.5", "5e-1"),
        ("0", "-0"),
        ("0", "0.000e7"),
        ("-12.5", "-1250e-2"),
        ("007", "7"),
    ] {
        assert_eq!(number(one), number(other), "{one} {other}");
    }
    assert_eq!(number("-0"), number("0"));
    assert!(!number("-0").is_negative());
    assert!(number("-1").is_negative());
    assert!(number("0.0").is_zero());
    assert!(!number("0.1").is_zero());
}

#[test]
fn zero_is_the_number_zero_is_written_as() {
    assert_eq!(Decimal::zero(), number("0"));
    assert_eq!(Decimal::zero(), number("-0.0e5"));
}

#[test]
fn a_text_without_a_digit_is_no_number() {
    for text in ["", "-", ".", "e5", "-.e1"] {
        assert_eq!(Decimal::read(text), None, "{text}");
    }
    assert!(Decimal::read(".5").is_some());
}

#[test]
fn a_whole_number_is_one_whatever_its_spelling() {
    for whole in ["0", "1", "1.0", "1e3", "12.50e1", "-3", "1e400", "0.0"] {
        assert!(number(whole).is_integer(), "{whole}");
    }
    for fraction in ["0.5", "1.01", "1e-1", "12.5", "-0.25"] {
        assert!(!number(fraction).is_integer(), "{fraction}");
    }
}

#[test]
fn numbers_compare_as_numbers() {
    let ascending = [
        "-1e400", "-2", "-1.5", "-1", "-0.5", "0", "1e-400", "0.1", "0.125", "1", "1.0001", "2",
        "10", "1e400",
    ];
    for (at, low) in ascending.iter().enumerate() {
        for (other, high) in ascending.iter().enumerate() {
            assert_eq!(
                number(low).compare(&number(high)),
                at.cmp(&other),
                "{low} {high}"
            );
        }
    }
    assert_eq!(number("2.0").compare(&number("2")), Ordering::Equal);
    assert_eq!(number("-0").compare(&number("0")), Ordering::Equal);
}

#[test]
fn an_exponent_past_the_furthest_is_held_there() {
    assert_eq!(
        number("1e99999999999999999999"),
        number("1e1000000000000000")
    );
    assert_eq!(
        number("1e-99999999999999999999"),
        number("1e-1000000000000000")
    );
    assert_eq!(
        number("1e1000000000000000").compare(&number("1e999999999999999")),
        Ordering::Greater
    );
}

#[test]
fn a_count_is_a_whole_number_that_is_not_negative() {
    assert_eq!(number("0").count(), Some(0));
    assert_eq!(number("2.0").count(), Some(2));
    assert_eq!(number("1e3").count(), Some(1000));
    assert_eq!(number("18446744073709551615").count(), Some(u64::MAX));
    assert_eq!(number("18446744073709551616").count(), Some(u64::MAX));
    assert_eq!(number("1e30").count(), Some(u64::MAX));
    assert_eq!(number("1e19").count(), Some(10_000_000_000_000_000_000));
    assert_eq!(number("-1").count(), None);
    assert_eq!(number("1.5").count(), None);
    assert_eq!(number("-0").count(), Some(0));
}

#[test]
fn a_multiple_is_divided_exactly() {
    for (value, divisor) in [
        ("10", "2"),
        ("4.5", "1.5"),
        ("0.0075", "0.0001"),
        ("0.3", "0.1"),
        ("12391239123", "1e-8"),
        ("0", "7"),
        ("1e400", "5"),
        ("-6", "3"),
        ("1e18", "1e17"),
        ("123456789e9", "123456789"),
        // Ten to an odd power: each bit of the power counts, the lowest too.
        ("1e3", "8"),
    ] {
        assert!(
            number(value).is_multiple_of(&number(divisor)),
            "{value} {divisor}"
        );
    }
    for (value, divisor) in [
        ("7", "2"),
        ("35", "1.5"),
        ("0.00751", "0.0001"),
        ("1e308", "0.123456789"),
        ("0.5", "1"),
        ("1e-400", "1"),
        ("1e400", "3"),
        ("11", "10"),
        ("5", "0"),
    ] {
        assert!(
            !number(value).is_multiple_of(&number(divisor)),
            "{value} {divisor}"
        );
    }
    assert_eq!(number("0.0001").precision(), 1);
    assert_eq!(number("123.456").precision(), 6);
}

#[test]
fn a_number_costs_its_significant_digits_and_zero_one() {
    assert_eq!(number("123.456").cost(), 6);
    assert_eq!(number("1000").cost(), 1);
    assert_eq!(number("-0.05").cost(), 1);
    assert_eq!(number("0").cost(), 1);
    assert_eq!(number("0.000").cost(), 1);
}

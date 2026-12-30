use super::*;

fn nanos(number: &str, unit: Unit) -> Option<u128> {
    decimal(number, unit).map(|span| span.as_nanos())
}

#[test]
fn a_whole_number_counts_its_unit() {
    assert_eq!(nanos("3", Unit::Second), Some(3_000_000_000));
    assert_eq!(nanos("2500", Unit::Millisecond), Some(2_500_000_000));
    assert_eq!(nanos("10", Unit::Second), Some(10_000_000_000));
    assert_eq!(nanos("007", Unit::Second), Some(7_000_000_000));
    assert_eq!(nanos("2", Unit::Minute), Some(120_000_000_000));
    assert_eq!(nanos("1", Unit::Hour), Some(3_600_000_000_000));
    assert_eq!(nanos("1", Unit::Day), Some(86_400_000_000_000));
    assert_eq!(nanos("1", Unit::Week), Some(604_800_000_000_000));
}

#[test]
fn a_fraction_and_an_exponent_are_read_exactly() {
    assert_eq!(nanos("1.5", Unit::Second), Some(1_500_000_000));
    assert_eq!(nanos("0.250", Unit::Second), Some(250_000_000));
    assert_eq!(nanos("2500.5", Unit::Millisecond), Some(2_500_500_000));
    assert_eq!(nanos("1e3", Unit::Millisecond), Some(1_000_000_000));
    assert_eq!(nanos("1E+3", Unit::Millisecond), Some(1_000_000_000));
    assert_eq!(nanos("25e-1", Unit::Millisecond), Some(2_500_000));
    assert_eq!(nanos("1.5e2", Unit::Second), Some(150_000_000_000));
    assert_eq!(nanos("0.000000001", Unit::Second), Some(1));
    assert_eq!(nanos("100e-2", Unit::Second), Some(1_000_000_000));
    // A double gives 0.1 as a little more than it is, and the text does not.
    assert_eq!(nanos("0.1", Unit::Second), Some(100_000_000));
    assert_eq!(nanos("1.5", Unit::Minute), Some(90_000_000_000));
    assert_eq!(nanos("0.25", Unit::Hour), Some(900_000_000_000));
    assert_eq!(nanos("1.5", Unit::Week), Some(907_200_000_000_000));
    // A digit carried past the digits written.
    assert_eq!(nanos("9.99", Unit::Day), Some(863_136_000_000_000));
}

#[test]
fn a_part_of_a_nanosecond_is_a_whole_one() {
    assert_eq!(nanos("1.0000001", Unit::Millisecond), Some(1_000_001));
    assert_eq!(nanos("0.0000000015", Unit::Second), Some(2));
    assert_eq!(nanos("1e-10", Unit::Second), Some(1));
    assert_eq!(
        nanos("1e-99999999999999999999999999999999999999999", Unit::Second),
        Some(1)
    );
    assert_eq!(nanos("1.5000000000", Unit::Second), Some(1_500_000_000));
    // A minute is 60 × 10⁹ nanoseconds, so its parts are counted after
    // the digits are multiplied.
    assert_eq!(nanos("0.000000001", Unit::Minute), Some(60));
    assert_eq!(nanos("0.0000000001", Unit::Minute), Some(6));
    assert_eq!(nanos("0.00000000001", Unit::Minute), Some(1));
    assert_eq!(nanos("0.00000000002", Unit::Minute), Some(2));
    assert_eq!(nanos("1e-21", Unit::Week), Some(1));
}

#[test]
fn zero_is_no_time_however_it_is_written() {
    for zero in [
        "0",
        "-0",
        "000",
        "0.000",
        "-0.0e5",
        "0e-999999999999999999999999999999999999999",
    ] {
        assert_eq!(decimal(zero, Unit::Week), Some(Duration::ZERO), "{zero}");
    }
}

#[test]
fn less_than_nothing_is_no_time() {
    for negative in ["-1", "-0.5", "-1e-30", "-2500"] {
        assert_eq!(decimal(negative, Unit::Millisecond), None, "{negative}");
    }
}

#[test]
fn what_is_no_decimal_number_is_none() {
    for unread in [
        "", "-", "+1", ".5", "5.", "1..5", "1.2.3", "1e", "1e+", "1e-", "e3", "1e3.5", "1e3e3",
        "1 ", " 1", "1,5", "0x10", "inf", "NaN", "١", "--1", "1-",
    ] {
        assert_eq!(decimal(unread, Unit::Second), None, "{unread:?}");
    }
}

#[test]
fn the_longest_duration_is_read_and_no_longer() {
    let longest = format!("{}.999999999", u64::MAX);
    assert_eq!(decimal(&longest, Unit::Second), Some(Duration::MAX));
    let past = format!("{}.9999999991", u64::MAX);
    assert_eq!(decimal(&past, Unit::Second), None);
    assert_eq!(
        decimal(&format!("{}", u128::from(u64::MAX) + 1), Unit::Second),
        None
    );
    for long in [
        "1e400",
        "1e30",
        "1e99999999999999999999999999999999999999999",
        "340282366920938463463374607431768211456",
        "99999999999999999999999999999999999999.5e-6",
    ] {
        assert_eq!(decimal(long, Unit::Millisecond), None, "{long}");
    }
    // Digits that a part of a nanosecond brings past a `u128`.
    assert_eq!(
        decimal("340282366920938463463374607431768211455.5e-9", Unit::Second),
        None
    );
    // The longest in weeks, and a week more.
    let weeks = u64::MAX / 604_800;
    assert_eq!(
        decimal(&weeks.to_string(), Unit::Week),
        Some(Duration::from_secs(weeks * 604_800))
    );
    assert_eq!(decimal(&(weeks + 1).to_string(), Unit::Week), None);
}

#[test]
fn a_text_of_the_most_bytes_is_read_and_a_longer_one_is_not() {
    // Zeros before the digits, as a header may write them, are read up to
    // the bound, and a byte more is no number this reads.
    let most = format!("{}1", "0".repeat(MOST_DECIMAL_BYTES - 1));
    assert_eq!(
        decimal(&most, Unit::Millisecond),
        Some(Duration::from_millis(1))
    );
    let longer = format!("0{most}");
    assert_eq!(longer.len(), MOST_DECIMAL_BYTES + 1);
    assert_eq!(decimal(&longer, Unit::Millisecond), None);
    assert_eq!(MOST_DECIMAL_BYTES, 128);
}

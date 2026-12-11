use super::*;
use crate::{Options, parse};

fn nanos(number: &str, unit: TimeUnit) -> Option<u128> {
    duration(number, unit).map(|span| span.as_nanos())
}

#[test]
fn a_whole_number_counts_its_unit() {
    assert_eq!(nanos("3", TimeUnit::Seconds), Some(3_000_000_000));
    assert_eq!(nanos("2500", TimeUnit::Millis), Some(2_500_000_000));
    assert_eq!(nanos("10", TimeUnit::Seconds), Some(10_000_000_000));
}

#[test]
fn a_fraction_and_an_exponent_are_read_exactly() {
    assert_eq!(nanos("1.5", TimeUnit::Seconds), Some(1_500_000_000));
    assert_eq!(nanos("0.250", TimeUnit::Seconds), Some(250_000_000));
    assert_eq!(nanos("2500.5", TimeUnit::Millis), Some(2_500_500_000));
    assert_eq!(nanos("1e3", TimeUnit::Millis), Some(1_000_000_000));
    assert_eq!(nanos("1E+3", TimeUnit::Millis), Some(1_000_000_000));
    assert_eq!(nanos("25e-1", TimeUnit::Millis), Some(2_500_000));
    assert_eq!(nanos("1.5e2", TimeUnit::Seconds), Some(150_000_000_000));
    assert_eq!(nanos("0.000000001", TimeUnit::Seconds), Some(1));
    assert_eq!(nanos("100e-2", TimeUnit::Seconds), Some(1_000_000_000));
    // A double gives 0.1 as a little more than it is, and the text does not.
    assert_eq!(nanos("0.1", TimeUnit::Seconds), Some(100_000_000));
}

#[test]
fn a_part_of_a_nanosecond_is_a_whole_one() {
    assert_eq!(nanos("1.0000001", TimeUnit::Millis), Some(1_000_001));
    assert_eq!(nanos("0.0000000015", TimeUnit::Seconds), Some(2));
    assert_eq!(nanos("1e-10", TimeUnit::Seconds), Some(1));
    assert_eq!(
        nanos(
            "1e-99999999999999999999999999999999999999999",
            TimeUnit::Seconds
        ),
        Some(1)
    );
    assert_eq!(
        nanos("1.5000000000", TimeUnit::Seconds),
        Some(1_500_000_000)
    );
}

#[test]
fn zero_is_no_time_however_it_is_written() {
    for zero in [
        "0",
        "-0",
        "0.000",
        "-0.0e5",
        "0e-999999999999999999999999999999999999999",
    ] {
        assert_eq!(
            duration(zero, TimeUnit::Seconds),
            Some(Duration::ZERO),
            "{zero}"
        );
    }
}

#[test]
fn less_than_nothing_is_no_time() {
    for negative in ["-1", "-0.5", "-1e-30", "-2500"] {
        assert_eq!(duration(negative, TimeUnit::Millis), None, "{negative}");
    }
}

#[test]
fn the_longest_duration_is_read_and_no_longer() {
    let longest = format!("{}.999999999", u64::MAX);
    assert_eq!(duration(&longest, TimeUnit::Seconds), Some(Duration::MAX));
    let past = format!("{}.9999999991", u64::MAX);
    assert_eq!(duration(&past, TimeUnit::Seconds), None);
    assert_eq!(
        duration(&format!("{}", u128::from(u64::MAX) + 1), TimeUnit::Seconds),
        None
    );
    for long in [
        "1e400",
        "1e30",
        "1e99999999999999999999999999999999999999999",
        "340282366920938463463374607431768211456",
        "99999999999999999999999999999999999999.5e-6",
    ] {
        assert_eq!(duration(long, TimeUnit::Millis), None, "{long}");
    }
    // Digits that a part of a nanosecond brings past a `u128`.
    assert_eq!(
        duration(
            "340282366920938463463374607431768211455.5e-9",
            TimeUnit::Seconds
        ),
        None
    );
}

#[test]
fn a_node_reads_a_number_and_nothing_else() {
    let document = parse(
        r#"{"n": 2.5, "s": "3", "b": true, "z": null, "a": [1], "o": {}}"#,
        &Options::new(),
    )
    .expect("it is JSON");
    let read = |key| {
        document
            .find(&[crate::Step::Key(key)])
            .and_then(|node| node.duration(TimeUnit::Seconds))
    };
    assert_eq!(read("n"), Some(Duration::from_millis(2_500)));
    for other in ["s", "b", "z", "a", "o"] {
        assert_eq!(read(other), None, "{other}");
    }
}

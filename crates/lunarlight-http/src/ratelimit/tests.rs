use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn a_wait_is_whole_seconds_or_seconds_with_a_fraction() {
    assert_eq!(seconds("30"), Some(Duration::from_secs(30)));
    assert_eq!(seconds(" 1.5\t"), Some(Duration::from_millis(1_500)));
    assert_eq!(seconds("0"), Some(Duration::ZERO));
    assert_eq!(seconds("0.000"), Some(Duration::ZERO));
    for unread in [
        "", " ", "-1", "+1", "1e3", "inf", "NaN", ".5", "5.", "1.2.3", "1 2", "1,5", "soon",
    ] {
        assert_eq!(seconds(unread), None, "{unread:?}");
    }
}

#[test]
fn a_number_longer_than_is_read_is_none() {
    let longest = format!("{}1", "0".repeat(MOST_VALUE_BYTES - 1));
    assert_eq!(seconds(&longest), Some(Duration::from_secs(1)));
    assert_eq!(
        seconds(&format!(" {longest}\t")),
        Some(Duration::from_secs(1))
    );
    assert_eq!(seconds(&format!("0{longest}")), None);
    assert_eq!(reset(&longest), Some(Reset::After(Duration::from_secs(1))));
    assert_eq!(reset(&format!("0{longest}")), None);
}

#[test]
fn a_wait_too_long_to_hold_is_none() {
    let huge = format!("1{}", "0".repeat(40));
    assert_eq!(seconds(&huge), None);
    let longest = format!("{}.999999999", u64::MAX);
    assert_eq!(seconds(&longest), Some(Duration::MAX));
    assert_eq!(seconds(&format!("{}", u128::from(u64::MAX) + 1)), None);
}

#[test]
fn a_number_of_seconds_is_read_exactly_as_it_is_written() {
    // A double holds a little less than each of these.
    assert_eq!(seconds("0.1"), Some(Duration::from_millis(100)));
    assert_eq!(
        seconds("999999999.001"),
        Some(Duration::new(999_999_999, 1_000_000))
    );
    // A part of a nanosecond is a whole one, so the wait is never shorter.
    assert_eq!(seconds("0.0000000001"), Some(Duration::from_nanos(1)));
    assert_eq!(seconds("1.0000000015"), Some(Duration::new(1, 2)));
    assert_eq!(
        reset("1793448300.001"),
        Some(Reset::At(at("2026-10-31T12:05:00.001Z")))
    );
    assert_eq!(
        reset("999999999.9999999999"),
        Some(Reset::At(at("2001-09-09T01:46:40Z")))
    );
    assert_eq!(
        reset("999999999.999999999"),
        Some(Reset::After(Duration::new(999_999_999, 999_999_999)))
    );
}

#[test]
fn a_reset_below_a_billion_seconds_is_a_wait_and_from_a_billion_a_moment() {
    assert_eq!(reset("0"), Some(Reset::After(Duration::ZERO)));
    assert_eq!(reset("432"), Some(Reset::After(Duration::from_secs(432))));
    assert_eq!(
        reset(" 2.25 "),
        Some(Reset::After(Duration::from_millis(2_250)))
    );
    assert_eq!(
        reset("999999999.5"),
        Some(Reset::After(Duration::from_millis(999_999_999_500)))
    );
    assert_eq!(
        reset("1000000000"),
        Some(Reset::At(at("2001-09-09T01:46:40Z")))
    );
    assert_eq!(
        reset("1793448300"),
        Some(Reset::At(at("2026-10-31T12:05:00Z")))
    );
    assert_eq!(
        reset("1793448300.125"),
        Some(Reset::At(at("2026-10-31T12:05:00.125Z")))
    );
}

#[test]
fn a_reset_is_a_timestamp_or_an_http_date_where_it_is_no_number() {
    assert_eq!(
        reset("2026-10-31T12:05:00.000Z"),
        Some(Reset::At(at("2026-10-31T12:05:00Z")))
    );
    assert_eq!(
        reset(" 2026-10-31T13:05:00+01:00 "),
        Some(Reset::At(at("2026-10-31T12:05:00Z")))
    );
    assert_eq!(
        reset("Sat, 31 Oct 2026 12:05:00 GMT"),
        Some(Reset::At(at("2026-10-31T12:05:00Z")))
    );
    for unread in ["", "soon", "-5", "2026-10-31", "1e9"] {
        assert_eq!(reset(unread), None, "{unread:?}");
    }
}

#[test]
fn a_moment_past_what_a_timestamp_holds_is_none() {
    // Past the year 9999, and past what a signed duration holds.
    assert_eq!(reset("300000000000"), None);
    assert_eq!(reset("99999999999999999999"), None);
}

#[test]
fn a_count_is_digits_alone() {
    assert_eq!(count("0"), Some(0));
    assert_eq!(count(" 4999\t"), Some(4_999));
    assert_eq!(count(&u64::MAX.to_string()), Some(u64::MAX));
    for unread in ["", " ", "+1", "-1", "1.0", "ten", "184467440737095516160"] {
        assert_eq!(count(unread), None, "{unread:?}");
    }
}

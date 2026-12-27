use std::time::Duration;

use lunarlight_said::Says as _;

use super::*;

fn read(text: &str) -> Result<Duration, &'static str> {
    read_duration(text).map_err(DurationError::kind)
}

#[test]
fn each_part_is_read_in_its_unit() {
    for (text, seconds) in [
        ("PT20M", 1_200),
        ("PT1H30M", 5_400),
        ("PT2H", 7_200),
        ("PT1H2M3S", 3_723),
        ("PT45S", 45),
        ("P1D", 86_400),
        ("P2W", 1_209_600),
        ("P1W1D", 691_200),
        ("P1DT2H", 93_600),
        ("PT36H", 129_600),
        ("PT0S", 0),
        ("P0D", 0),
        ("PT90M", 5_400),
        ("pt1h30m", 5_400),
        ("P1dT1h", 90_000),
        ("PT007M", 420),
    ] {
        assert_eq!(read(text), Ok(Duration::from_secs(seconds)), "{text}");
    }
}

#[test]
fn the_last_part_may_have_a_fraction() {
    assert_eq!(read("PT1.5H"), Ok(Duration::from_mins(90)));
    assert_eq!(read("PT1,5H"), Ok(Duration::from_mins(90)));
    assert_eq!(read("PT1M2.25S"), Ok(Duration::from_millis(62_250)));
    assert_eq!(read("P0.5D"), Ok(Duration::from_hours(12)));
    assert_eq!(read("PT0.000000001S"), Ok(Duration::from_nanos(1)));
    // A part of a nanosecond is a whole one.
    assert_eq!(read("PT0.0000000001S"), Ok(Duration::from_nanos(1)));
    assert_eq!(read("PT0.0000000000S"), Ok(Duration::ZERO));
    // Only the last part written.
    assert_eq!(read("PT1.5H30M"), Err("syntax"));
    assert_eq!(read("P1.5DT1H"), Err("syntax"));
}

#[test]
fn years_and_months_have_no_one_length() {
    assert_eq!(read("P1Y"), Err("calendar"));
    assert_eq!(read("P1M"), Err("calendar"));
    assert_eq!(read("P0Y2M"), Err("calendar"));
    assert_eq!(read("P0.5Y"), Err("calendar"));
    assert_eq!(
        read("P99999999999999999999999999999999999999999Y"),
        Err("calendar")
    );
    // None of them is no length at all.
    assert_eq!(read("P0Y0M1D"), Ok(Duration::from_hours(24)));
    assert_eq!(read("P0.0Y"), Ok(Duration::ZERO));
    // A month after the `T` is a minute.
    assert_eq!(read("PT1M"), Ok(Duration::from_secs(60)));
}

#[test]
fn what_is_not_written_as_a_duration_is_refused() {
    for text in [
        "",
        "P",
        "PT",
        "T1H",
        "1H",
        "P1",
        "PT1",
        "P1DT",
        "PT1H1H",
        "PT1M1H",
        "P1D1W",
        "P1H",
        "PT1D",
        "PTH",
        "PT.5H",
        "PT1.H",
        "PT1..5H",
        "PT1.5.5H",
        "-PT1H",
        "+PT1H",
        " PT1H",
        "PT1H ",
        "PT1 H",
        "PT1HT1M",
        "PT1X",
        "PT-1H",
        "PT1e3S",
        "PT١H",
        "P1DTT1H",
        "PT1H\u{0}",
    ] {
        assert_eq!(read(text), Err("syntax"), "{text:?}");
    }
}

#[test]
fn a_duration_past_the_most_is_refused() {
    let most = Duration::new(MOST_SECONDS, 999_999_999);
    assert_eq!(read("PT9223372036854775807.999999999S"), Ok(most));
    assert_eq!(read("PT9223372036854775808S"), Err("too_long"));
    assert_eq!(read("PT18446744073709551616S"), Err("too_long"));
    assert_eq!(read("PT9223372036854775807.9999999991S"), Err("too_long"));
    assert_eq!(
        read("P99999999999999999999999999999999999999999W"),
        Err("too_long")
    );
    // Each part within what a `Duration` holds, and their sum past it.
    assert_eq!(read("PT1H18446744073709551615S"), Err("too_long"));
    // Each part and their sum within, and the sum past the most.
    assert_eq!(read("P15250284452471W3DT15H30M8S"), Err("too_long"));
    assert_eq!(
        read("P15250284452471W3DT15H30M7S"),
        Ok(Duration::from_secs(MOST_SECONDS))
    );
    assert_eq!(MOST_SECONDS, u64::try_from(i64::MAX).unwrap());
}

#[test]
fn a_kind_names_itself_and_says_what_it_is() {
    assert_eq!(
        DurationError::ALL.map(DurationError::kind),
        ["syntax", "calendar", "too_long"]
    );
    for error in DurationError::ALL {
        let id = format!("jsonld.duration.{}", error.kind());
        assert_eq!(error.said().id(), id);
    }
    assert_eq!(
        DurationError::Syntax.to_string(),
        "the text is not written as ISO 8601 writes a duration"
    );
    assert_eq!(
        DurationError::Calendar.to_string(),
        "the duration counts years or months, which have no one length"
    );
    assert_eq!(
        DurationError::TooLong.to_string(),
        "the duration is longer than is read"
    );
}

#[test]
fn a_duration_is_written_in_hours_minutes_and_seconds() {
    for (duration, written) in [
        (Duration::ZERO, "PT0S"),
        (Duration::from_secs(45), "PT45S"),
        (Duration::from_secs(60), "PT1M"),
        (Duration::from_mins(20), "PT20M"),
        (Duration::from_secs(3_600), "PT1H"),
        (Duration::from_secs(3_723), "PT1H2M3S"),
        (Duration::from_secs(3_603), "PT1H3S"),
        (Duration::from_mins(90), "PT1H30M"),
        (Duration::from_hours(36), "PT36H"),
        (Duration::from_millis(250), "PT0.25S"),
        (Duration::from_nanos(1), "PT0.000000001S"),
        (Duration::from_millis(3_600_500), "PT1H0.5S"),
        (Duration::from_millis(62_250), "PT1M2.25S"),
        (
            Duration::new(MOST_SECONDS, 999_999_999),
            "PT2562047788015215H30M7.999999999S",
        ),
    ] {
        assert_eq!(write_duration(duration), written, "{duration:?}");
        assert_eq!(read(written), Ok(duration), "{written}");
    }
}

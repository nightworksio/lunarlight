use super::*;

fn written(length: Duration) -> String {
    write(length).unwrap()
}

fn rate(count: u32, per: Unit) -> Rate {
    Rate::new(NonZeroU32::new(count).unwrap(), per)
}

#[test]
fn a_length_is_written_in_its_largest_whole_unit_and_read_back() {
    for text in [
        "250ms", "45s", "30m", "12h", "90d", "2w", "1500ms", "61s", "0s",
    ] {
        let length = read(text).unwrap();
        assert_eq!(write(length).as_deref(), Some(text));
        assert_eq!(read(&written(length)), Ok(length));
    }
    assert_eq!(write(Duration::from_hours(48)).as_deref(), Some("2d"));
    assert_eq!(write(Duration::from_hours(336)).as_deref(), Some("2w"));
    assert_eq!(write(Duration::from_secs(60)).as_deref(), Some("1m"));
    assert_eq!(
        write(Duration::from_millis(60_001)).as_deref(),
        Some("60001ms")
    );
}

#[test]
fn a_length_is_a_whole_number_and_a_unit() {
    for (text, milliseconds) in [
        ("250ms", 250),
        ("45s", 45_000),
        ("30m", 1_800_000),
        ("12h", 43_200_000),
        ("14d", 1_209_600_000),
        ("2w", 1_209_600_000),
        ("007h", 25_200_000),
        (" 30 m ", 1_800_000),
        ("0s", 0),
        ("00m", 0),
        ("0w", 0),
    ] {
        assert_eq!(
            read(text),
            Ok(Duration::from_millis(milliseconds)),
            "{text}"
        );
    }
}

#[test]
fn a_text_that_is_no_length_says_why() {
    for (text, refused) in [
        ("", Error::Empty),
        (" \t", Error::Empty),
        ("ms", Error::Number),
        ("d", Error::Number),
        ("-1d", Error::Number),
        ("+5m", Error::Number),
        ("1.5h", Error::Number),
        ("1,5h", Error::Number),
        ("1_000s", Error::Number),
        ("٣s", Error::Number),
        ("14", Error::Unit { meant: None }),
        ("0", Error::Unit { meant: None }),
        ("14y", Error::Unit { meant: Some("s") }),
        ("5hh", Error::Unit { meant: Some("h") }),
        ("5ss", Error::Unit { meant: Some("s") }),
        ("5mss", Error::Unit { meant: Some("ms") }),
        ("5min", Error::Unit { meant: None }),
        ("5 months", Error::Unit { meant: None }),
        ("30M", Error::Ambiguous),
        ("30H", Error::Ambiguous),
        ("30MS", Error::Ambiguous),
        ("30mS", Error::Ambiguous),
        ("99999999999999999w", Error::TooLarge),
        ("99999999999999999999999s", Error::TooLarge),
        ("99999999999999999999999x", Error::Unit { meant: Some("s") }),
        ("99999999999999999999999", Error::Unit { meant: None }),
    ] {
        assert_eq!(read(text), Err(refused), "{text}");
    }
}

#[test]
fn a_length_is_held_to_the_most_milliseconds() {
    assert_eq!(
        read("9007199254740991ms"),
        Ok(Duration::from_millis(MOST_MILLISECONDS))
    );
    assert_eq!(read("9007199254740992ms"), Err(Error::TooLarge));
    assert_eq!(
        read("9007199254740s"),
        Ok(Duration::from_millis(MOST_MILLISECONDS / 1_000 * 1_000))
    );
    assert_eq!(read("9007199254741s"), Err(Error::TooLarge));
    assert_eq!(
        write(Duration::from_millis(MOST_MILLISECONDS)).as_deref(),
        Some("9007199254740991ms")
    );
    // A length read refuses is written by no language either.
    assert_eq!(write(Duration::from_millis(MOST_MILLISECONDS + 1)), None);
    // Below a millisecond is left off, so the last one is written whole.
    let last = Duration::from_millis(MOST_MILLISECONDS) + Duration::from_nanos(999_999);
    assert_eq!(write(last).as_deref(), Some("9007199254740991ms"));
    assert_eq!(write(Duration::MAX), None);
}

#[test]
fn a_text_is_held_to_its_length_before_it_is_read() {
    let long = format!("{}s", "0".repeat(MOST_TEXT_BYTES));
    assert_eq!(read(&long), Err(Error::TooLong));
    assert_eq!(read(&long[1..]), Ok(Duration::ZERO));
    assert_eq!(
        Rate::read(&format!("1/{}", " ".repeat(MOST_TEXT_BYTES))),
        Err(Error::TooLong)
    );
    // A rate as long as a text may be is read.
    let longest = format!("1/s{}", " ".repeat(MOST_TEXT_BYTES - 3));
    assert_eq!(longest.len(), MOST_TEXT_BYTES);
    assert_eq!(Rate::read(&longest), Ok(rate(1, Unit::Second)));
}

#[test]
fn below_a_millisecond_is_left_off() {
    assert_eq!(write(Duration::from_nanos(999_999)).as_deref(), Some("0s"));
    assert_eq!(write(Duration::from_micros(1_500)).as_deref(), Some("1ms"));
    assert_eq!(write(Duration::new(60, 1)).as_deref(), Some("1m"));
}

#[test]
fn every_unit_has_one_symbol_and_one_length() {
    let symbols: Vec<&str> = Unit::ALL.iter().map(|unit| unit.name()).collect();
    assert_eq!(symbols, ["ms", "s", "m", "h", "d", "w"]);
    for unit in Unit::ALL {
        assert_eq!(Unit::read(unit.name()), Ok(unit));
        assert_eq!(Unit::named(unit.name()), Some(unit));
    }
    let lengths: Vec<u64> = Unit::ALL.iter().map(|unit| unit.milliseconds()).collect();
    assert_eq!(
        lengths,
        [1, 1_000, 60_000, 3_600_000, 86_400_000, 604_800_000]
    );
    assert!(Unit::Millisecond < Unit::Week);
    assert_eq!(NEAREST.len(), Unit::ALL.len());
}

#[test]
fn a_rate_is_a_count_a_slash_and_a_unit() {
    for (text, read) in [
        ("5/s", rate(5, Unit::Second)),
        ("120/m", rate(120, Unit::Minute)),
        ("007/h", rate(7, Unit::Hour)),
        ("10000/d", rate(10_000, Unit::Day)),
        ("3/w", rate(3, Unit::Week)),
        ("1/ms", rate(1, Unit::Millisecond)),
        (" 120 / m ", rate(120, Unit::Minute)),
        ("4294967295/s", rate(u32::MAX, Unit::Second)),
    ] {
        assert_eq!(Rate::read(text), Ok(read), "{text}");
    }
}

#[test]
fn a_text_that_is_no_rate_says_why() {
    for (text, refused) in [
        ("", Error::Empty),
        ("120", Error::Rate),
        ("120m", Error::Rate),
        ("/m", Error::Number),
        ("-1/m", Error::Number),
        ("+1/m", Error::Number),
        ("1.5/m", Error::Number),
        ("0/m", Error::Zero),
        ("00/s", Error::Zero),
        ("120/", Error::Unit { meant: None }),
        ("120/min", Error::Unit { meant: None }),
        ("120/mm", Error::Unit { meant: Some("m") }),
        ("120/M", Error::Ambiguous),
        ("4294967296/s", Error::TooMany),
        ("99999999999999999999999/s", Error::TooMany),
        (
            "99999999999999999999999/x",
            Error::Unit { meant: Some("s") },
        ),
        ("4294967296/M", Error::Ambiguous),
        ("4294967296/0", Error::Unit { meant: Some("s") }),
    ] {
        assert_eq!(Rate::read(text), Err(refused), "{text}");
    }
}

#[test]
fn a_rate_is_written_as_it_is_read() {
    for text in ["5/s", "120/m", "7/h", "10000/d", "1/ms", "2/w"] {
        assert_eq!(Rate::read(text).unwrap().to_string(), text);
    }
    assert_eq!(Rate::read("007/h").unwrap().to_string(), "7/h");
}

#[test]
fn a_rate_exceeds_another_only_where_it_allows_more_in_the_same_time() {
    let per_minute = rate(120, Unit::Minute);
    assert!(rate(3, Unit::Second).exceeds(&per_minute));
    assert!(!rate(2, Unit::Second).exceeds(&per_minute));
    assert!(!per_minute.exceeds(&rate(2, Unit::Second)));
    assert!(!rate(7_200, Unit::Hour).exceeds(&per_minute));
    assert!(rate(7_201, Unit::Hour).exceeds(&per_minute));
    assert!(per_minute.exceeds(&rate(7_199, Unit::Hour)));
    assert!(!rate(172_800, Unit::Day).exceeds(&per_minute));
    assert!(rate(172_801, Unit::Day).exceeds(&per_minute));
    assert!(rate(u32::MAX, Unit::Millisecond).exceeds(&rate(u32::MAX, Unit::Week)));
    assert!(!rate(1, Unit::Week).exceeds(&rate(1, Unit::Week)));
}

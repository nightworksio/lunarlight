//! `lunarlight_calendar` counts any date and any number of days without
//! stopping the process, and its counts hold together.
//!
//! A date is counted exactly where its year has its month and its month its
//! day, and the count is read back as the date. The day after it is the
//! next count, a weekday further, and the same day 400 years on is
//! [`ERA`] days further. Any count within the years an `i64` of days holds
//! is a date that is counted as itself, and one past them is still answered.
//!
//! A text is a date, a time or a moment of RFC 3339 by the same calendar: a
//! date's text is taken exactly where the date is counted, and a moment is a
//! date, a `T` and a time.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_calendar::{
    ERA, civil, days, days_in, is_date, is_date_time, is_time, leap, weekday,
};

/// The furthest year and count that are held to the rest: within them no
/// sum comes near the bounds of an `i64`, past which each stays at its bound.
const YEARS: u64 = 1 << 54;
const DAYS: u64 = 1 << 62;

#[derive(Debug, Arbitrary)]
struct Input {
    year: i64,
    month: i8,
    day: i8,
    count: i64,
    text: String,
}

/// What is so of one date.
fn date(year: i64, month: i64, day: i64) {
    let last = days_in(year, month);
    let counted = days(year, month, day);
    assert_eq!(counted.is_some(), (1..=last).contains(&day));
    assert_eq!(last == 0, !(1..=12).contains(&month));
    assert!(last == 0 || (28..=31).contains(&last));
    assert_eq!(days_in(year, 2) == 29, leap(year));
    if (0..=9999).contains(&year) && (0..=99).contains(&month) && (0..=99).contains(&day) {
        let text = format!("{year:04}-{month:02}-{day:02}");
        assert_eq!(is_date(&text), counted.is_some(), "{text}");
        assert_eq!(
            is_date_time(&format!("{text}T00:00:00Z")),
            counted.is_some()
        );
    }
    let Some(count) = counted.filter(|_| year.unsigned_abs() <= YEARS) else {
        return;
    };
    assert_eq!(civil(count), (year, month, day));
    let after = if day < last {
        (year, month, day + 1)
    } else if month < 12 {
        (year, month + 1, 1)
    } else {
        (year + 1, 1, 1)
    };
    assert_eq!(civil(count + 1), after);
    assert_eq!(days(after.0, after.1, after.2), Some(count + 1));
    assert_eq!(weekday(count + 1), (weekday(count) + 1) % 7);
    assert_eq!(days(year + 400, month, day), Some(count + ERA));
}

fuzz_target!(|input: Input| {
    let (month, day) = (i64::from(input.month), i64::from(input.day));
    // As it is, and as a year and a month a date often has.
    date(input.year, month, day);
    date(input.year % 10_000, month.rem_euclid(13), day);

    let (year, month, day) = civil(input.count);
    assert!((0..7).contains(&weekday(input.count)));
    if input.count.unsigned_abs() <= DAYS {
        assert_eq!(days(year, month, day), Some(input.count));
    }

    let text = input.text.as_str();
    if is_date(text) {
        let numbers: Vec<i64> = text
            .split('-')
            .map(|part| part.parse().expect("a date is digits"))
            .collect();
        assert!(
            matches!(numbers.as_slice(), [year, month, day] if days(*year, *month, *day).is_some()),
            "{text}"
        );
    }
    let parts = text
        .split_at_checked(10)
        .filter(|(_, time)| time.starts_with(['T', 't']));
    let moment = parts.is_some_and(|(date, time)| is_date(date) && is_time(&time[1..]));
    assert_eq!(is_date_time(text), moment, "{text:?}");
});

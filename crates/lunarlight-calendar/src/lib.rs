//! Layer 0, base: the proleptic Gregorian calendar as numbers, a date as
//! the days from 1 January 1970 and back, whether a year is a leap year, the
//! days of a month, and the day of the week.
//!
//! A date is checked, compared and stepped through as a count of days:
//!
//! - [`days`] counts the days from 1 January 1970 to a date, negative before
//!   it, or answers `None` for a month or a day the year does not have, and
//!   [`civil`] is the date a count is, both by Howard Hinnant's algorithms.
//! - [`leap`] is whether a year has a 29 February, and [`days_in`] the days
//!   of a month in a year, and 0 for a month there is not: the one leap-year
//!   rule every component that holds a date to the calendar asks, `ident` a
//!   birth date in a personal number and `ical` the days a recurrence walks
//!   through.
//! - [`weekday`] is the day of the week a count is, Monday as 0, the one rule
//!   `ical` walks a week by, and [`ERA`] the days of 400 years, after which
//!   every date and weekday repeats.
//! - [`is_date`], [`is_time`] and [`is_date_time`] are whether a text is a
//!   date, a time or a moment as RFC 3339 writes one, its day held to
//!   [`days_in`]: the one grammar `schema`'s formats and `cloudevents`'
//!   `time` read a moment by.
//!
//! ```rust
//! use lunarlight_calendar::{civil, days, days_in, leap, weekday};
//!
//! assert_eq!(days(2000, 3, 1), Some(11_017));
//! assert_eq!(days(2100, 2, 29), None);
//! assert_eq!(civil(11_017), (2000, 3, 1));
//! assert_eq!(days_in(2100, 2), 28);
//! assert_eq!(days_in(2000, 2), 29);
//! assert!(leap(2000) && !leap(2100));
//! assert_eq!(weekday(11_017), 2);
//! ```
//!
//! The days are counted in eras of 400 years, each of the same length, from
//! a year that starts in March, so that a leap day is the last of its year
//! and the months before it never move.
//!
//! Each count takes any year, the year 0 and those before it among them, and
//! works in whole numbers, so a date far from 1970 is counted as exactly as
//! one near it. A date within the years a calendar holds comes nowhere near
//! the bounds of an `i64`; each sum saturates rather than wraps all the same,
//! so a year past about 2.5 × 10¹⁶ counts to the bound and not past it.
//!
//! A month or a day the year does not have, such as month 13 or 31
//! February, is no date, and [`days`] answers `None` for it rather than the
//! count of the date the formula would roll it into, so a caller cannot
//! take a date that is not there for the one after it.
//!
//! The TypeScript package counts in doubles, so it answers the years
//! within 24 trillion of the year 0, whose days are all counted below
//! 2⁵³, and refuses the rest; the vectors past them are this crate's alone.
//!
//! Each count is a `const fn`, and the crate names nothing. The answers are in
//! `vectors/calendar/`, for every implementation that reads them.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod rfc3339;

pub use rfc3339::{is_date, is_date_time, is_time};

/// The days of a 400-year era, after which the calendar's dates and
/// weekdays repeat: a walk through dates that has met no day it looks
/// for within one era will meet none, as a recurrence that names no day
/// the calendar holds does not.
///
/// ```rust
/// use lunarlight_calendar::{ERA, days};
///
/// assert_eq!(days(2400, 1, 1), days(2000, 1, 1).map(|day| day + ERA));
/// ```
pub const ERA: i64 = 146_097;

/// The days from 1 March of the year 0 to 1 January 1970.
const EPOCH: i64 = 719_468;

/// The days from 1 January 1970 to `year`-`month`-`day`, negative before it,
/// or `None` where the year has no such month or the month no such day.
///
/// The formula alone would count month 13 as the next year's January and 31
/// February as a day of March, a date [`civil`] never gives back, so the
/// date is held to [`days_in`] first and a caller is told it is not there.
///
/// ```rust
/// use lunarlight_calendar::days;
///
/// assert_eq!(days(1970, 1, 1), Some(0));
/// assert_eq!(days(2000, 3, 1), Some(11_017));
/// assert_eq!(days(1969, 12, 31), Some(-1));
/// assert_eq!(days(2024, 2, 31), None);
/// assert_eq!(days(2024, 13, 1), None);
/// ```
#[must_use]
pub const fn days(year: i64, month: i64, day: i64) -> Option<i64> {
    if day < 1 || day > days_in(year, month) {
        return None;
    }
    let year = if month <= 2 {
        year.saturating_sub(1)
    } else {
        year
    };
    let era = year.div_euclid(400);
    let of_era = year.saturating_sub(era.saturating_mul(400));
    let shifted = if month > 2 {
        month.saturating_sub(3)
    } else {
        month.saturating_add(9)
    };
    let of_year = shifted
        .saturating_mul(153)
        .saturating_add(2)
        .div_euclid(5)
        .saturating_add(day)
        .saturating_sub(1);
    let of_cycle = of_era
        .saturating_mul(365)
        .saturating_add(of_era.div_euclid(4))
        .saturating_sub(of_era.div_euclid(100))
        .saturating_add(of_year);
    Some(
        era.saturating_mul(ERA)
            .saturating_add(of_cycle)
            .saturating_sub(EPOCH),
    )
}

/// The year, the month and the day `days` from 1 January 1970.
///
/// ```rust
/// use lunarlight_calendar::civil;
///
/// assert_eq!(civil(0), (1970, 1, 1));
/// assert_eq!(civil(-1), (1969, 12, 31));
/// ```
#[must_use]
pub const fn civil(days: i64) -> (i64, i64, i64) {
    let days = days.saturating_add(EPOCH);
    let era = days.div_euclid(ERA);
    let of_cycle = days.saturating_sub(era.saturating_mul(ERA));
    let of_era = of_cycle
        .saturating_sub(of_cycle.div_euclid(1460))
        .saturating_add(of_cycle.div_euclid(36_524))
        .saturating_sub(of_cycle.div_euclid(ERA.saturating_sub(1)))
        .div_euclid(365);
    let of_year = of_cycle.saturating_sub(
        of_era
            .saturating_mul(365)
            .saturating_add(of_era.div_euclid(4))
            .saturating_sub(of_era.div_euclid(100)),
    );
    let shifted = of_year.saturating_mul(5).saturating_add(2).div_euclid(153);
    let day = of_year
        .saturating_sub(shifted.saturating_mul(153).saturating_add(2).div_euclid(5))
        .saturating_add(1);
    let month = if shifted < 10 {
        shifted.saturating_add(3)
    } else {
        shifted.saturating_sub(9)
    };
    let year = of_era
        .saturating_add(era.saturating_mul(400))
        .saturating_add(if month <= 2 { 1 } else { 0 });
    (year, month, day)
}

/// Whether `year` is a leap year, whose February has 29 days: a multiple
/// of 4 and not of 100, or of 400, the year 0 and those before it among
/// them, since the calendar is run back past the year it was taken up in.
/// Each crate that holds a date to the calendar asks here or [`days_in`],
/// so that none counts a leap year apart, and one that asks of a year
/// alone, as a year's length or a 29 February does, needs no month.
///
/// ```rust
/// use lunarlight_calendar::leap;
///
/// assert!(leap(2024));
/// assert!(leap(2000));
/// assert!(!leap(1900));
/// assert!(leap(-4));
/// ```
#[must_use]
pub const fn leap(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

/// The days of `month`, from 1 to 12, in `year`, or 0 where there is no
/// such month: February has 29 in a [`leap`] year.
///
/// ```rust
/// use lunarlight_calendar::days_in;
///
/// assert_eq!(days_in(2024, 2), 29);
/// assert_eq!(days_in(1900, 2), 28);
/// assert_eq!(days_in(2024, 13), 0);
/// ```
#[must_use]
pub const fn days_in(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// The day of the week of the day `days` from 1 January 1970, from 0 for
/// Monday to 6 for Sunday, in the order ISO 8601 counts a week in: 1
/// January 1970 was a Thursday, 3. A week is seven days before 1970 as
/// after it, so a count before it is a weekday too.
///
/// ```rust
/// use lunarlight_calendar::weekday;
///
/// assert_eq!(weekday(0), 3);
/// assert_eq!(weekday(4), 0);
/// assert_eq!(weekday(-1), 2);
/// ```
#[must_use]
pub const fn weekday(days: i64) -> i64 {
    days.saturating_add(3).rem_euclid(7)
}

#[cfg(test)]
mod tables;
#[cfg(test)]
mod tests;

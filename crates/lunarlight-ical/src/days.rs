//! The proleptic Gregorian calendar as numbers: a day as the days from 1
//! January 1970, counted by `lunarlight-calendar`, and a wall clock as the
//! seconds from then as if it were UTC's.
//!
//! A recurrence is worked out on the wall clock, day by day and second by
//! second, and numbers make each step an addition. Every number here is a
//! day or a second within the years `jiff` holds, so none comes near the
//! bounds of an `i64`; each sum saturates rather than wraps all the same.

use jiff::civil::{Date, DateTime};
use lunarlight_calendar as calendar;

/// The seconds of a day.
pub(crate) const DAY: i64 = 86_400;

/// The days of a 400-year cycle of the Gregorian calendar, after which its
/// dates and weekdays repeat: the most days a recurrence is walked through.
pub(crate) const CYCLE: i64 = calendar::ERA;

/// The days of `year`.
pub(crate) fn year_length(year: i64) -> i64 {
    if calendar::leap(year) { 366 } else { 365 }
}

/// The day `date` is, from 1970. A `jiff` date is one the calendar has,
/// so it always counts.
pub(crate) fn of_date(date: Date) -> i64 {
    calendar::days(
        i64::from(date.year()),
        i64::from(date.month()),
        i64::from(date.day()),
    )
    .unwrap_or_default()
}

/// The first day of `month`, from 1 to 12, of `year`, from 1970: a day
/// every year has, so it always counts.
pub(crate) fn first_of(year: i64, month: i64) -> i64 {
    calendar::days(year, month, 1).unwrap_or_default()
}

/// The wall clock `wall` as seconds from 1970, as if it were UTC's.
pub(crate) fn of_wall(wall: DateTime) -> i64 {
    of_date(wall.date())
        .saturating_mul(DAY)
        .saturating_add(i64::from(wall.hour()).saturating_mul(3600))
        .saturating_add(i64::from(wall.minute()).saturating_mul(60))
        .saturating_add(i64::from(wall.second()))
}

/// The wall clock `seconds` from 1970 as if it were UTC's, or nothing
/// outside the years `jiff` holds.
pub(crate) fn to_wall(seconds: i64) -> Option<DateTime> {
    let days = seconds.div_euclid(DAY);
    let rest = seconds.rem_euclid(DAY);
    let (year, month, day) = calendar::civil(days);
    DateTime::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(day).ok()?,
        i8::try_from(rest.div_euclid(3600)).ok()?,
        i8::try_from(rest.rem_euclid(3600).div_euclid(60)).ok()?,
        i8::try_from(rest.rem_euclid(60)).ok()?,
        0,
    )
    .ok()
}

#[cfg(test)]
mod tests;

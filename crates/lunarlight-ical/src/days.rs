//! The proleptic Gregorian calendar as numbers: a day as the days from 1
//! January 1970, by Howard Hinnant's algorithms, and a wall clock as the
//! seconds from then as if it were UTC's.
//!
//! A recurrence is worked out on the wall clock, day by day and second by
//! second, and numbers make each step an addition. Every number here is a
//! day or a second within the years `jiff` holds, so none comes near the
//! bounds of an `i64`; each sum saturates rather than wraps all the same.

use jiff::civil::{Date, DateTime};

/// The seconds of a day.
pub(crate) const DAY: i64 = 86_400;

/// The days of a 400-year cycle of the Gregorian calendar, after which its
/// dates and weekdays repeat: the most days a recurrence is walked through.
pub(crate) const CYCLE: i64 = 146_097;

/// The days from 1 January 1970 to `year`-`month`-`day`.
pub(crate) fn from_civil(year: i64, month: i64, day: i64) -> i64 {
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
    era.saturating_mul(CYCLE)
        .saturating_add(of_cycle)
        .saturating_sub(719_468)
}

/// The year, month and day `days` from 1 January 1970.
pub(crate) fn civil(days: i64) -> (i64, i64, i64) {
    let days = days.saturating_add(719_468);
    let era = days.div_euclid(CYCLE);
    let of_cycle = days.saturating_sub(era.saturating_mul(CYCLE));
    let of_era = of_cycle
        .saturating_sub(of_cycle.div_euclid(1460))
        .saturating_add(of_cycle.div_euclid(36_524))
        .saturating_sub(of_cycle.div_euclid(CYCLE.saturating_sub(1)))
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
        .saturating_add(i64::from(month <= 2));
    (year, month, day)
}

/// The day of the week of the day `days` from 1970, Monday as 0: 1 January
/// 1970 was a Thursday.
pub(crate) fn weekday(days: i64) -> i64 {
    days.saturating_add(3).rem_euclid(7)
}

/// Whether `year` has a 29th of February.
pub(crate) fn leap(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

/// The days of `month` in `year`.
pub(crate) fn month_length(year: i64, month: i64) -> i64 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The days of `year`.
pub(crate) fn year_length(year: i64) -> i64 {
    if leap(year) { 366 } else { 365 }
}

/// The day `date` is, from 1970.
pub(crate) fn of_date(date: Date) -> i64 {
    from_civil(
        i64::from(date.year()),
        i64::from(date.month()),
        i64::from(date.day()),
    )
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
    let (year, month, day) = civil(days);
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

//! The parts of a date, in UTC.

use lunarlight_calendar::{civil, days, days_in, weekday};
use lunarlight_exposition::number::double;

use crate::function::DatePart;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// The `part` of the date `seconds` since 1970 is in.
pub(crate) fn part(part: DatePart, seconds: i64) -> f64 {
    let day = seconds.div_euclid(DAY);
    let (year, month, of_month) = civil(day);
    double(match part {
        DatePart::DaysInMonth => days_in(year, month),
        DatePart::DayOfMonth => of_month,
        // The calendar counts from Monday, and this from Sunday.
        DatePart::DayOfWeek => weekday(day).saturating_add(1).rem_euclid(7),
        // 1 January is a date of every year, so it always counts.
        DatePart::DayOfYear => {
            days(year, 1, 1).map_or(1, |first| day.saturating_sub(first).saturating_add(1))
        }
        DatePart::Hour => seconds.rem_euclid(DAY).div_euclid(HOUR),
        DatePart::Minute => seconds.rem_euclid(HOUR).div_euclid(MINUTE),
        DatePart::Month => month,
        DatePart::Year => year,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_part_is_that_of_the_day() {
        // 2024-02-29T23:59:59Z, a Thursday, and 1969-12-31T23:59:59Z.
        for (part_of, leap, before) in [
            (DatePart::DaysInMonth, 29.0, 31.0),
            (DatePart::DayOfMonth, 29.0, 31.0),
            (DatePart::DayOfWeek, 4.0, 3.0),
            (DatePart::DayOfYear, 60.0, 365.0),
            (DatePart::Hour, 23.0, 23.0),
            (DatePart::Minute, 59.0, 59.0),
            (DatePart::Month, 2.0, 12.0),
            (DatePart::Year, 2024.0, 1969.0),
        ] {
            let found = [part(part_of, 1_709_251_199), part(part_of, -1)];
            assert_eq!(Some(found), Some([leap, before]), "{part_of:?}");
        }
        // 1970-01-04 was a Sunday.
        let sunday = Some(part(DatePart::DayOfWeek, 3 * DAY));
        assert_eq!(sunday, Some(0.0));
    }
}

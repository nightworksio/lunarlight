//! The second a file was last changed at, written as an HTTP date (RFC
//! 9110, section 5.6.7): `Sun, 06 Nov 1994 08:49:37 GMT`.

/// The last second an HTTP date writes: the end of the year 9999.
pub(super) const LAST: u64 = 253_402_300_799;

/// The days of the week, the first the one 1970 began on.
const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];

/// The months, the first the one a year of the count below begins with:
/// a year that begins in March ends with the day a leap year adds.
const MONTHS: [&str; 12] = [
    "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "Jan", "Feb",
];

/// `second`, counted from the start of 1970, as an HTTP date; nothing past
/// [`LAST`], where a year has more than four digits.
///
/// The date is counted in whole numbers from the days since 1970, by eras
/// of 400 years, which are each as many days, in years that begin in
/// March. No clock and no zone is read: the date is of GMT.
pub(super) fn written(second: u64) -> Option<String> {
    if second > LAST {
        return None;
    }
    let (days, within) = (second / 86_400, second % 86_400);
    let (hour, minute, second) = (within / 3600, within % 3600 / 60, within % 60);
    // The days since the first of March of the year 0, which starts an era.
    let since = days.saturating_add(719_468);
    let (era, day_of_era) = (since / 146_097, since % 146_097);
    // Each fourth year has a day more, each hundredth has not, and the
    // last of the era has.
    let leaps = (day_of_era / 1460)
        .saturating_sub(day_of_era / 36_524)
        .saturating_add(day_of_era / 146_096);
    let year_of_era = day_of_era.saturating_sub(leaps) / 365;
    let before = (year_of_era.saturating_mul(365))
        .saturating_add(year_of_era / 4)
        .saturating_sub(year_of_era / 100);
    let day_of_year = day_of_era.saturating_sub(before);
    // From March, the months are 153 days to each five.
    let month = (day_of_year.saturating_mul(5).saturating_add(2)) / 153;
    let started = (month.saturating_mul(153).saturating_add(2)) / 5;
    let day = day_of_year.saturating_sub(started).saturating_add(1);
    // January and February are of the year after the one that began in
    // March.
    let year = (era.saturating_mul(400))
        .saturating_add(year_of_era)
        .saturating_add(u64::from(month >= 10));
    let name = |names: &[&'static str], at: u64| {
        let at = usize::try_from(at).unwrap_or(usize::MAX);
        names.get(at).copied().unwrap_or_default()
    };
    let (weekday, month) = (name(&DAYS, days % 7), name(&MONTHS, month));
    Some(format!(
        "{weekday}, {day:02} {month} {year:04} {hour:02}:{minute:02}:{second:02} GMT"
    ))
}

#[cfg(test)]
mod tests;

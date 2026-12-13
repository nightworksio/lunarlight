use jiff::civil::date;
use lunarlight_calendar as calendar;

use super::{of_date, of_wall, to_wall, weekday, year_length};

#[test]
fn a_date_is_its_days_from_1970() {
    assert_eq!(of_date(date(2026, 12, 24)), calendar::days(2026, 12, 24));
    assert_eq!(of_date(date(1970, 1, 1)), 0);
}

#[test]
fn a_day_has_its_weekday_and_a_year_its_length() {
    assert_eq!(weekday(0), 3);
    assert_eq!(weekday(calendar::days(2026, 12, 21)), 0);
    assert_eq!(weekday(-1), 2);
    assert_eq!(
        [
            year_length(2000),
            year_length(2100),
            year_length(2028),
            year_length(2026)
        ],
        [366, 365, 366, 365]
    );
}

#[test]
fn a_wall_clock_is_its_seconds_in_the_years_jiff_holds() {
    let wall = date(2026, 12, 24).at(9, 30, 15, 0);
    assert_eq!(to_wall(of_wall(wall)), Some(wall));
    assert_eq!(to_wall(-1), Some(date(1969, 12, 31).at(23, 59, 59, 0)));
    assert_eq!(
        to_wall(calendar::days(10_000, 1, 1).saturating_mul(86_400)),
        None
    );
}

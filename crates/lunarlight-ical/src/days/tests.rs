use jiff::civil::date;

use super::{
    civil, from_civil, leap, month_length, of_date, of_wall, to_wall, weekday, year_length,
};

#[test]
fn the_calendar_counts_days_both_ways_across_every_century() {
    for (year, month, day, days) in [
        (1970, 1, 1, 0),
        (2000, 3, 1, 11_017),
        (1969, 12, 31, -1),
        (-1, 12, 31, -719_529),
        (-9999, 1, 1, -4_371_587),
        (9999, 12, 31, 2_932_896),
    ] {
        assert_eq!(from_civil(year, month, day), days, "{year}-{month}-{day}");
        assert_eq!(civil(days), (year, month, day));
    }
    assert_eq!(of_date(date(2026, 12, 24)), from_civil(2026, 12, 24));
}

#[test]
fn a_day_has_its_weekday_and_a_month_and_a_year_their_lengths() {
    assert_eq!(weekday(0), 3);
    assert_eq!(weekday(from_civil(2026, 12, 21)), 0);
    assert_eq!(weekday(-1), 2);
    assert_eq!(
        [leap(2000), leap(2100), leap(2028), leap(2027)],
        [true, false, true, false]
    );
    assert_eq!(
        [
            month_length(2028, 2),
            month_length(2027, 2),
            month_length(2026, 4),
            month_length(2026, 12)
        ],
        [29, 28, 30, 31]
    );
    assert_eq!([year_length(2028), year_length(2026)], [366, 365]);
}

#[test]
fn a_wall_clock_is_its_seconds_in_the_years_jiff_holds() {
    let wall = date(2026, 12, 24).at(9, 30, 15, 0);
    assert_eq!(to_wall(of_wall(wall)), Some(wall));
    assert_eq!(to_wall(-1), Some(date(1969, 12, 31).at(23, 59, 59, 0)));
    assert_eq!(
        to_wall(from_civil(10_000, 1, 1).saturating_mul(86_400)),
        None
    );
}

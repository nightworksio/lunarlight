use super::{ERA, civil, days, days_in, leap, weekday};

#[test]
fn the_calendar_counts_days_both_ways_across_every_century() {
    for (year, month, day, count) in [
        (1970, 1, 1, 0),
        (1969, 12, 31, -1),
        (2000, 2, 29, 11_016),
        (2000, 3, 1, 11_017),
        (0, 3, 1, -719_468),
        (0, 2, 29, -719_469),
        (-1, 12, 31, -719_529),
        (-400, 3, 1, -865_565),
        (-9999, 1, 1, -4_371_587),
        (9999, 12, 31, 2_932_896),
    ] {
        assert_eq!(days(year, month, day), count, "{year}-{month}-{day}");
        assert_eq!(civil(count), (year, month, day), "{count}");
    }
}

#[test]
fn every_day_of_eight_centuries_is_the_day_after_the_one_before() {
    let mut before = civil(days(-400, 1, 1).saturating_sub(1));
    for count in days(-400, 1, 1)..days(401, 1, 1) {
        let (year, month, day) = civil(count);
        assert_eq!(days(year, month, day), count);
        let (last_year, last_month, last_day) = before;
        if day == 1 {
            assert_eq!(last_day, days_in(last_year, last_month), "{year}-{month}");
        } else {
            assert_eq!(
                (year, month, day.saturating_sub(1)),
                (last_year, last_month, last_day)
            );
        }
        before = (year, month, day);
    }
}

#[test]
fn a_months_days_are_the_gregorian_calendars_run_back_past_its_start() {
    let lengths: Vec<i64> = (1..=12).map(|month| days_in(2023, month)).collect();
    assert_eq!(lengths, [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]);
    for (year, february) in [
        (2024, 29),
        (2000, 29),
        (1900, 28),
        (2100, 28),
        (0, 29),
        (-4, 29),
        (-1, 28),
        (-100, 28),
        (-400, 29),
        (1, 28),
    ] {
        assert_eq!(days_in(year, 2), february, "{year}");
        assert_eq!(leap(year), february == 29, "{year}");
    }
    for month in [0, 13, -1] {
        assert_eq!(days_in(2024, month), 0, "{month}");
    }
}

#[test]
fn a_day_has_the_weekday_of_its_date() {
    for (year, month, day, of_week) in [
        (1970, 1, 1, 3),
        (1969, 12, 31, 2),
        (2026, 12, 21, 0),
        (2000, 1, 1, 5),
        (2000, 2, 29, 1),
        (1582, 10, 15, 4),
        (1, 1, 1, 0),
        (9999, 12, 31, 4),
    ] {
        assert_eq!(
            weekday(days(year, month, day)),
            of_week,
            "{year}-{month}-{day}"
        );
    }
}

#[test]
fn each_day_is_the_weekday_after_the_one_before_and_an_era_repeats_them() {
    let first = days(-400, 1, 1);
    for count in first..days(401, 1, 1) {
        assert_eq!(
            weekday(count.saturating_add(1)),
            weekday(count).saturating_add(1).rem_euclid(7),
            "{count}"
        );
        assert_eq!(
            weekday(count.saturating_add(146_097)),
            weekday(count),
            "{count}"
        );
    }
}

#[test]
fn every_date_and_weekday_repeats_after_an_era() {
    for (year, month, day) in [(1970, 1, 1), (2000, 2, 29), (-1, 12, 31), (2024, 7, 15)] {
        let count = days(year, month, day);
        let later = count.saturating_add(ERA);
        assert_eq!(days(year.saturating_add(400), month, day), later);
        assert_eq!(civil(later), (year.saturating_add(400), month, day));
        assert_eq!(weekday(later), weekday(count));
    }
}

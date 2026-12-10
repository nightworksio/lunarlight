use jiff::civil::{DateTime, date};

use super::{Ends, MOST_TIMES, walk};
use crate::days::{CYCLE, from_civil};
use crate::rule::Rule;

fn never(_: DateTime) -> bool {
    false
}

fn ends(last: (i64, i64, i64), skip_to: Option<i64>) -> Ends<'static> {
    Ends {
        last_day: from_civil(last.0, last.1, last.2),
        skip_to,
        past_until: &never,
    }
}

fn rule(text: &str) -> Rule {
    Rule::parse(text).unwrap()
}

#[test]
fn the_start_is_not_among_the_times_but_counts() {
    let start = date(2026, 1, 1).at(9, 0, 0, 0);
    let walked = walk(
        &rule("FREQ=DAILY;COUNT=3"),
        start,
        &ends((2027, 1, 1), None),
    );
    assert_eq!(
        walked.times,
        [
            date(2026, 1, 2).at(9, 0, 0, 0),
            date(2026, 1, 3).at(9, 0, 0, 0)
        ]
    );
    assert!(!walked.cut_short);
}

#[test]
fn a_walk_without_a_count_starts_at_the_period_of_the_day_it_skips_to() {
    let start = date(2000, 1, 1).at(0, 0, 0, 0);
    let skip = Some(from_civil(2026, 6, 15));
    let walked = walk(&rule("FREQ=MONTHLY"), start, &ends((2026, 9, 1), skip));
    assert_eq!(walked.times.first(), Some(&date(2026, 6, 1).at(0, 0, 0, 0)));
    // June, July, August, and the 1st of September, the last day.
    assert_eq!(walked.times.len(), 4);
    let counted = walk(
        &rule("FREQ=MONTHLY;COUNT=400"),
        start,
        &ends((2026, 9, 1), skip),
    );
    assert_eq!(
        counted.times.first(),
        Some(&date(2000, 2, 1).at(0, 0, 0, 0))
    );
    let weekly = walk(
        &rule("FREQ=WEEKLY;INTERVAL=3"),
        start,
        &ends((2026, 9, 1), skip),
    );
    assert!(
        weekly
            .times
            .iter()
            .all(|time| *time > date(2026, 5, 1).at(0, 0, 0, 0))
    );
}

#[test]
fn the_days_examined_end_a_walk_at_a_cycle_of_the_calendar() {
    let start = date(2026, 1, 1).at(0, 0, 0, 0);
    let walked = walk(
        &rule("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30"),
        start,
        &ends((9999, 1, 1), None),
    );
    assert_eq!(walked.times, []);
    assert!(walked.cut_short);
    let daily = walk(
        &rule("FREQ=DAILY;BYMONTH=2;BYMONTHDAY=30"),
        start,
        &ends((9999, 1, 1), None),
    );
    assert!(daily.cut_short);
    // Four hundred years of periods are examined, and the 401st is not.
    let last = from_civil(2026, 1, 1).saturating_add(CYCLE);
    let yearly = walk(&rule("FREQ=YEARLY"), start, &ends((9999, 1, 1), None));
    assert_eq!(yearly.times.len(), 399);
    assert!(yearly.cut_short);
    assert!(last > 0);
}

#[test]
fn a_walk_names_at_most_its_bound_of_times() {
    let start = date(2026, 1, 1).at(0, 0, 0, 0);
    let walked = walk(&rule("FREQ=SECONDLY"), start, &ends((2027, 1, 1), None));
    assert_eq!(walked.times.len(), MOST_TIMES);
    assert!(walked.cut_short);
}

#[test]
fn a_walk_stops_at_its_until_and_at_the_end_of_the_years() {
    let start = date(2026, 1, 1).at(0, 0, 0, 0);
    let until = |wall: DateTime| wall > date(2026, 1, 3).at(0, 0, 0, 0);
    let bounded = Ends {
        last_day: from_civil(2027, 1, 1),
        skip_to: None,
        past_until: &until,
    };
    assert_eq!(walk(&rule("FREQ=DAILY"), start, &bounded).times.len(), 2);
    let late = date(9999, 12, 30).at(0, 0, 0, 0);
    let walked = walk(&rule("FREQ=DAILY"), late, &ends((10_000, 2, 1), None));
    assert_eq!(walked.times, [date(9999, 12, 31).at(0, 0, 0, 0)]);
    assert!(!walked.cut_short);
    let hourly = walk(
        &rule("FREQ=HOURLY;INTERVAL=25"),
        late,
        &ends((10_000, 2, 1), None),
    );
    assert_eq!(hourly.times, [date(9999, 12, 31).at(1, 0, 0, 0)]);
}

#[test]
fn a_rule_of_hours_finds_its_places_however_long_its_interval() {
    let start = date(2026, 1, 1).at(0, 0, 0, 0);
    let walked = walk(
        &rule("FREQ=MINUTELY;INTERVAL=1500;COUNT=3"),
        start,
        &ends((2027, 1, 1), None),
    );
    assert_eq!(
        walked.times,
        [
            date(2026, 1, 2).at(1, 0, 0, 0),
            date(2026, 1, 3).at(2, 0, 0, 0)
        ]
    );
    let none = walk(
        &rule("FREQ=MINUTELY;BYSECOND=60"),
        start,
        &ends((2026, 1, 2), None),
    );
    assert_eq!(none.times, []);
    assert!(!none.cut_short);
    // Every 25 hours is nine o'clock again 24 times later, and each day
    // between holds an hour the rule counts that BYHOUR does not name.
    let past_nine = walk(
        &rule("FREQ=HOURLY;INTERVAL=25;BYHOUR=9"),
        date(2026, 1, 1).at(9, 0, 0, 0),
        &ends((2026, 2, 1), None),
    );
    assert_eq!(past_nine.times, [date(2026, 1, 26).at(9, 0, 0, 0)]);
}

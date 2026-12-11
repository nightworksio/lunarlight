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

#[test]
fn a_set_position_reaches_its_time_without_the_period_s_being_listed() {
    // Every second of a year is 31 million times a period, and four
    // hundred of them are walked: each pick is found by its place alone.
    let every = "BYDAY=MO,TU,WE,TH,FR,SA,SU;BYHOUR=0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23;\
        BYMINUTE=0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,\
        28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50,51,52,53,54,55,\
        56,57,58,59;BYSECOND=0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,\
        24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50,51,\
        52,53,54,55,56,57,58,59,60";
    let start = date(2026, 1, 1).at(0, 0, 0, 0);
    let first = walk(
        &rule(&format!("FREQ=YEARLY;BYSETPOS=1;{every}")),
        start,
        &ends((9999, 1, 1), None),
    );
    assert_eq!(first.times.len(), 399);
    assert_eq!(first.times.first(), Some(&date(2027, 1, 1).at(0, 0, 0, 0)));
    assert_eq!(first.times.last(), Some(&date(2425, 1, 1).at(0, 0, 0, 0)));
    assert!(first.cut_short);
    let last = walk(
        &rule(&format!("FREQ=YEARLY;BYSETPOS=-1;COUNT=3;{every}")),
        start,
        &ends((9999, 1, 1), None),
    );
    assert_eq!(
        last.times,
        [
            date(2026, 12, 31).at(23, 59, 59, 0),
            date(2027, 12, 31).at(23, 59, 59, 0)
        ]
    );
    // With no position, the times are offered one at a time until the
    // count is reached, and the rest of the year is never reached.
    let counted = walk(
        &rule(&format!("FREQ=YEARLY;COUNT=3;{every}")),
        start,
        &ends((9999, 1, 1), None),
    );
    assert_eq!(
        counted.times,
        [
            date(2026, 1, 1).at(0, 0, 1, 0),
            date(2026, 1, 1).at(0, 0, 2, 0)
        ]
    );
}

#[test]
fn a_set_position_past_either_end_of_a_period_names_nothing() {
    let start = date(2026, 1, 5).at(9, 0, 0, 0);
    let ends = ends((2026, 1, 12), None);
    // A week of Monday, Wednesday and Friday holds three times: the third
    // from either end is its first or its last, and the fourth is none.
    let from_start = walk(
        &rule("FREQ=WEEKLY;BYDAY=MO,WE,FR;BYSETPOS=3,4"),
        start,
        &ends,
    );
    assert_eq!(from_start.times, [date(2026, 1, 9).at(9, 0, 0, 0)]);
    let from_end = walk(
        &rule("FREQ=WEEKLY;BYDAY=MO,WE,FR;BYSETPOS=-3,-4"),
        start,
        &ends,
    );
    assert_eq!(from_end.times, [date(2026, 1, 12).at(9, 0, 0, 0)]);
    // A place named twice, from the start and from the end, is one time.
    let twice = walk(
        &rule("FREQ=WEEKLY;BYDAY=MO,WE,FR;BYSETPOS=-1,2,3"),
        start,
        &ends,
    );
    assert_eq!(
        twice.times,
        [
            date(2026, 1, 7).at(9, 0, 0, 0),
            date(2026, 1, 9).at(9, 0, 0, 0)
        ]
    );
    // A day of no time of day holds no place to pick.
    let none = walk(&rule("FREQ=DAILY;BYSECOND=60;BYSETPOS=1"), start, &ends);
    assert_eq!(none.times, []);
    assert!(!none.cut_short);
}

#[test]
fn a_set_position_counts_across_the_days_and_the_times_of_a_period() {
    // The Mondays of January 2026 at nine and at five: the second time is
    // the 5th at five, and the second from the end the 26th at nine.
    let walked = walk(
        &rule("FREQ=MONTHLY;BYDAY=MO;BYHOUR=9,17;BYMINUTE=0;BYSETPOS=2,-2"),
        date(2026, 1, 5).at(9, 0, 0, 0),
        &ends((2026, 2, 28), None),
    );
    assert_eq!(
        walked.times,
        [
            date(2026, 1, 5).at(17, 0, 0, 0),
            date(2026, 1, 26).at(9, 0, 0, 0),
            date(2026, 2, 2).at(17, 0, 0, 0),
            date(2026, 2, 23).at(9, 0, 0, 0)
        ]
    );
}

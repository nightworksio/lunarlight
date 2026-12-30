use jiff::civil::{DateTime, date};
use lunarlight_calendar as calendar;

use super::{
    Budget, Ends, MOST_STEPS_OF_AN_EXPANSION, MOST_TIMES, MOST_TIMES_OF_AN_EXPANSION, Walked,
    walk as walk_within,
};
use crate::days::{CYCLE, DAY, of_wall};
use crate::rule::Rule;

/// The walk of `rule` from `start` within `ends`, with the whole budget of
/// an expansion.
fn walk(rule: &Rule, start: DateTime, ends: &Ends<'_>) -> Walked {
    walk_within(rule, start, ends, &mut Budget::new())
}

fn never(_: DateTime) -> bool {
    false
}

/// The ends of a walk to the end of the day `last`, from the wall clock
/// `from`.
fn ends(last: (i64, i64, i64), from: Option<DateTime>) -> Ends<'static> {
    Ends {
        from: from.map(of_wall),
        last: calendar::days(last.0, last.1, last.2)
            .unwrap()
            .saturating_add(1)
            .saturating_mul(DAY)
            .saturating_sub(1),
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
fn a_walk_without_a_count_starts_at_the_period_of_the_time_it_starts_from() {
    let start = date(2000, 1, 1).at(0, 0, 0, 0);
    let skip = Some(date(2026, 6, 15).at(0, 0, 0, 0));
    let walked = walk(&rule("FREQ=MONTHLY"), start, &ends((2026, 9, 1), skip));
    // July, August, and the 1st of September, the last day: the 1st of
    // June is before the time the walk starts from, and is not named. The
    // walk ends before October's period, which starts past its last day.
    assert_eq!(walked.times.first(), Some(&date(2026, 7, 1).at(0, 0, 0, 0)));
    assert_eq!(walked.times.len(), 3);
    assert_eq!(walked.offered, 3);
    let weekly = walk(
        &rule("FREQ=WEEKLY;INTERVAL=3"),
        start,
        &ends((2026, 9, 1), skip),
    );
    // Every third Saturday from the 1st of January 2000: the 13th of June
    // is one, before the 15th, and the 4th of July the next.
    assert_eq!(weekly.times.first(), Some(&date(2026, 7, 4).at(0, 0, 0, 0)));
    // A time to start from before the start starts at the start.
    let early = walk(
        &rule("FREQ=DAILY;INTERVAL=2"),
        date(2026, 6, 15).at(0, 0, 0, 0),
        &ends((2026, 6, 19), Some(date(2026, 1, 1).at(0, 0, 0, 0))),
    );
    assert_eq!(
        early.times,
        [
            date(2026, 6, 17).at(0, 0, 0, 0),
            date(2026, 6, 19).at(0, 0, 0, 0)
        ]
    );
}

#[test]
fn a_walk_names_a_time_at_either_of_its_ends_and_none_past_them() {
    let start = date(2026, 1, 1).at(0, 0, 0, 0);
    let second = |at: u8| date(2026, 6, 1).at(0, 0, at.try_into().unwrap(), 0);
    let within = |from: DateTime, last: DateTime| Ends {
        from: Some(of_wall(from)),
        last: of_wall(last),
        past_until: &never,
    };
    let walked = walk(&rule("FREQ=SECONDLY"), start, &within(second(3), second(5)));
    assert_eq!(walked.times, [second(3), second(4), second(5)]);
    assert!(!walked.cut_short);
    // The time after the last is offered, and ends the walk.
    assert_eq!(walked.offered, 4);
    let counted = walk(
        &rule("FREQ=SECONDLY;COUNT=100000000"),
        start,
        &within(second(3), second(5)),
    );
    assert_eq!(counted.times, [second(3), second(4), second(5)]);
    // Ends at one time name it alone.
    let alone = walk(
        &rule("FREQ=SECONDLY;COUNT=100000000"),
        start,
        &within(second(3), second(3)),
    );
    assert_eq!(alone.times, [second(3)]);
    // A period that starts at the last time is walked, and its time named.
    let daily = walk(
        &rule("FREQ=DAILY"),
        start,
        &within(start, date(2026, 1, 3).at(0, 0, 0, 0)),
    );
    assert_eq!(
        daily.times,
        [
            date(2026, 1, 2).at(0, 0, 0, 0),
            date(2026, 1, 3).at(0, 0, 0, 0)
        ]
    );
}

#[test]
fn a_dense_rule_names_a_late_window_without_the_times_before_it() {
    // Five months of seconds, of quarter minutes, or of half hours of every
    // day of a year are each more than a walk names: the times from the
    // window on are found all the same, and nothing before them is kept.
    let start = date(2026, 1, 1).at(0, 0, 0, 0);
    let from = date(2026, 6, 1).at(0, 0, 0, 0);
    let ends = Ends {
        from: Some(of_wall(from)),
        last: of_wall(from).saturating_add(9),
        past_until: &never,
    };
    for text in ["FREQ=SECONDLY", "FREQ=SECONDLY;COUNT=4294967295"] {
        let walked = walk(&rule(text), start, &ends);
        assert_eq!(walked.times.len(), 10, "{text}");
        assert_eq!(walked.times.first(), Some(&from), "{text}");
        assert!(!walked.cut_short, "{text}");
        assert_eq!(walked.offered, 11, "{text}");
    }
    let quarters = walk(
        &rule("FREQ=MINUTELY;BYSECOND=0,15,30,45"),
        start,
        &Ends {
            from: Some(of_wall(from)),
            last: of_wall(from).saturating_add(59),
            past_until: &never,
        },
    );
    assert_eq!(
        quarters.times,
        [
            from,
            date(2026, 6, 1).at(0, 0, 15, 0),
            date(2026, 6, 1).at(0, 0, 30, 0),
            date(2026, 6, 1).at(0, 0, 45, 0)
        ]
    );
    let days = (1..=31).map(|day: i32| day.to_string()).collect::<Vec<_>>();
    let hours = (0..24)
        .map(|hour: i32| hour.to_string())
        .collect::<Vec<_>>();
    let halves = walk(
        &rule(&format!(
            "FREQ=YEARLY;BYMONTH=1,2,3,4,5,6,7,8,9,10,11,12;BYMONTHDAY={};BYHOUR={};BYMINUTE=0,30",
            days.join(","),
            hours.join(",")
        )),
        start,
        &Ends {
            from: Some(of_wall(date(2026, 12, 31).at(0, 0, 0, 0))),
            last: of_wall(date(2026, 12, 31).at(0, 59, 59, 0)),
            past_until: &never,
        },
    );
    assert_eq!(
        halves.times,
        [
            date(2026, 12, 31).at(0, 0, 0, 0),
            date(2026, 12, 31).at(0, 30, 0, 0)
        ]
    );
    assert!(!halves.cut_short);
}

#[test]
fn a_count_numbers_the_times_before_the_time_a_walk_starts_from() {
    let start = date(2000, 1, 1).at(0, 0, 0, 0);
    let skip = Some(date(2026, 6, 1).at(0, 0, 0, 0));
    let named = |count: u32| {
        walk(
            &rule(&format!("FREQ=MONTHLY;COUNT={count}")),
            start,
            &ends((2026, 9, 1), skip),
        )
    };
    // The start and the 316 months to May 2026 are 317 times: a count of
    // them names none from June, one more names June, and three more the
    // summer, each offered and no time before it.
    assert_eq!(named(317).times, []);
    assert_eq!(named(317).offered, 1);
    assert_eq!(named(316).offered, 0);
    assert_eq!(named(318).times, [date(2026, 6, 1).at(0, 0, 0, 0)]);
    let summer = named(320);
    assert_eq!(
        summer.times,
        [
            date(2026, 6, 1).at(0, 0, 0, 0),
            date(2026, 7, 1).at(0, 0, 0, 0),
            date(2026, 8, 1).at(0, 0, 0, 0)
        ]
    );
    assert_eq!(summer.offered, 4);
    assert!(!summer.cut_short);
    // A time before the start is not among those counted.
    let late = walk(
        &rule("FREQ=DAILY;COUNT=3"),
        date(2026, 5, 30).at(12, 0, 0, 0),
        &ends((2026, 6, 30), skip),
    );
    assert_eq!(late.times, [date(2026, 6, 1).at(12, 0, 0, 0)]);
}

#[test]
fn a_count_past_its_until_before_the_time_a_walk_starts_from_ends_there() {
    // The times to 2001 are numbered, and the first past it ends the walk,
    // rather than four hundred years of days walked to a window after it.
    let start = date(2000, 1, 1).at(0, 0, 0, 0);
    let until = |wall: DateTime| wall > date(2001, 1, 1).at(0, 0, 0, 0);
    let ends = Ends {
        from: Some(of_wall(date(2400, 1, 1).at(0, 0, 0, 0))),
        last: of_wall(date(2400, 2, 1).at(0, 0, 0, 0)),
        past_until: &until,
    };
    let walked = walk(&rule("FREQ=DAILY;COUNT=1000000"), start, &ends);
    assert_eq!(walked.times, []);
    assert!(!walked.cut_short);
    assert_eq!(walked.offered, 0);
    // So does one past the last.
    let ends = Ends {
        from: Some(of_wall(date(2400, 1, 1).at(0, 0, 0, 0))),
        last: of_wall(date(2001, 1, 1).at(0, 0, 0, 0)),
        past_until: &never,
    };
    let walked = walk(&rule("FREQ=DAILY;COUNT=1000000"), start, &ends);
    assert_eq!(walked.times, []);
    assert!(!walked.cut_short);
}

#[test]
fn a_set_position_is_taken_from_the_time_a_walk_starts_from() {
    // The first and last Mondays of each month from 2000, from the 10th of
    // June 2026: the 1st of June is passed over, and the 29th is named.
    // Counted, the start and the two of each month to May are 634 times,
    // the 1st of June the 635th.
    let walked = walk(
        &rule("FREQ=MONTHLY;BYDAY=MO;BYSETPOS=1,-1"),
        date(2000, 1, 3).at(9, 0, 0, 0),
        &ends((2026, 7, 6), Some(date(2026, 6, 10).at(0, 0, 0, 0))),
    );
    assert_eq!(
        walked.times,
        [
            date(2026, 6, 29).at(9, 0, 0, 0),
            date(2026, 7, 6).at(9, 0, 0, 0)
        ]
    );
    let counted = walk(
        &rule("FREQ=MONTHLY;BYDAY=MO;BYSETPOS=1,-1;COUNT=637"),
        date(2000, 1, 3).at(9, 0, 0, 0),
        &ends((2026, 7, 6), Some(date(2026, 6, 10).at(0, 0, 0, 0))),
    );
    assert_eq!(counted.times, walked.times);
    let fewer = walk(
        &rule("FREQ=MONTHLY;BYDAY=MO;BYSETPOS=1,-1;COUNT=636"),
        date(2000, 1, 3).at(9, 0, 0, 0),
        &ends((2026, 7, 6), Some(date(2026, 6, 10).at(0, 0, 0, 0))),
    );
    assert_eq!(fewer.times, [date(2026, 6, 29).at(9, 0, 0, 0)]);
}

#[test]
fn a_set_position_at_the_time_a_walk_starts_from_is_named() {
    // The 1st of June 2026 at nine is the first Monday of its month, and
    // the walk starts from that very time, so it is among the times; and
    // counted, it is the 635th.
    let from = Some(date(2026, 6, 1).at(9, 0, 0, 0));
    let named = [
        date(2026, 6, 1).at(9, 0, 0, 0),
        date(2026, 6, 29).at(9, 0, 0, 0),
    ];
    let walked = walk(
        &rule("FREQ=MONTHLY;BYDAY=MO;BYSETPOS=1,-1"),
        date(2000, 1, 3).at(9, 0, 0, 0),
        &ends((2026, 6, 30), from),
    );
    assert_eq!(walked.times, named);
    let counted = walk(
        &rule("FREQ=MONTHLY;BYDAY=MO;BYSETPOS=1,-1;COUNT=635"),
        date(2000, 1, 3).at(9, 0, 0, 0),
        &ends((2026, 6, 30), from),
    );
    assert_eq!(counted.times, named[..1]);
}

#[test]
fn a_period_s_times_before_the_start_are_not_offered() {
    // Every second of 2026 is a place of its period, and the start is its
    // last: the walk offers it and the next year's first, and no other.
    let every = "BYDAY=MO,TU,WE,TH,FR,SA,SU;BYHOUR=0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23;\
        BYMINUTE=0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,\
        28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50,51,52,53,54,55,\
        56,57,58,59;BYSECOND=0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,\
        24,25,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50,51,\
        52,53,54,55,56,57,58,59";
    let start = date(2026, 12, 31).at(23, 59, 59, 0);
    for from in [None, Some(date(2026, 1, 1).at(0, 0, 0, 0))] {
        let walked = walk(
            &rule(&format!("FREQ=YEARLY;COUNT=2;{every}")),
            start,
            &ends((2027, 12, 31), from),
        );
        assert_eq!(walked.times, [date(2027, 1, 1).at(0, 0, 0, 0)]);
        assert_eq!(walked.offered, 3);
    }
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
    let last = calendar::days(2026, 1, 1).unwrap().saturating_add(CYCLE);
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
        from: None,
        last: calendar::days(2027, 1, 1).unwrap().saturating_mul(DAY),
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

#[test]
fn a_walk_takes_a_step_for_each_day_it_examines_and_stops_where_none_are_left() {
    let start = date(2026, 1, 1).at(9, 0, 0, 0);
    let mut budget = Budget {
        times: 100,
        steps: 3,
    };
    // A step lays out the one time of day, one examines the start's day,
    // and one the 2nd; the 3rd has none left.
    let walked = walk_within(
        &rule("FREQ=DAILY"),
        start,
        &ends((2026, 1, 10), None),
        &mut budget,
    );
    assert_eq!(walked.times, [date(2026, 1, 2).at(9, 0, 0, 0)]);
    assert!(walked.cut_short);
    assert_eq!(
        budget,
        Budget {
            times: 99,
            steps: 0
        }
    );
    // A walk after it is cut short before it names any.
    let after = walk_within(
        &rule("FREQ=WEEKLY"),
        start,
        &ends((2026, 1, 10), None),
        &mut budget,
    );
    assert_eq!(after.times, []);
    assert!(after.cut_short);
}

#[test]
fn a_walk_names_no_more_times_than_its_expansion_has_left() {
    let start = date(2026, 1, 1).at(9, 0, 0, 0);
    let mut budget = Budget {
        times: 2,
        steps: CYCLE,
    };
    let walked = walk_within(
        &rule("FREQ=DAILY"),
        start,
        &ends((2026, 1, 10), None),
        &mut budget,
    );
    assert_eq!(
        walked.times,
        [
            date(2026, 1, 2).at(9, 0, 0, 0),
            date(2026, 1, 3).at(9, 0, 0, 0)
        ]
    );
    assert!(walked.cut_short);
    // The start's day, the 2nd, the 3rd, and the 4th, whose time is the
    // one there were none left for; and the one time of day.
    assert_eq!(budget.times, 0);
    assert_eq!(budget.steps, CYCLE - 5);
    let after = walk_within(
        &rule("FREQ=DAILY"),
        start,
        &ends((2026, 1, 10), None),
        &mut budget,
    );
    assert_eq!(after.times, []);
    assert!(after.cut_short);
}

#[test]
fn a_rule_of_every_second_lays_out_the_seconds_of_a_day_before_it_walks() {
    let start = date(2026, 1, 1).at(0, 0, 0, 0);
    let ends = ends((2026, 1, 1), None);
    // Every second of a day is laid out, and then the day has no step.
    let mut budget = Budget {
        times: 100,
        steps: DAY,
    };
    let none = walk_within(&rule("FREQ=SECONDLY"), start, &ends, &mut budget);
    assert_eq!(none.times, []);
    assert!(none.cut_short);
    assert_eq!(budget.steps, 0);
    // One step short of laying them out, none is laid out at all.
    let mut short = Budget {
        times: 100,
        steps: DAY - 1,
    };
    let unlaid = walk_within(&rule("FREQ=SECONDLY"), start, &ends, &mut short);
    assert!(unlaid.cut_short);
    assert_eq!(unlaid.offered, 0);
    assert_eq!(short.steps, DAY - 1);
    // With one more, the day is examined and its times named.
    let mut enough = Budget {
        times: 3,
        steps: DAY + 1,
    };
    let walked = walk_within(&rule("FREQ=SECONDLY"), start, &ends, &mut enough);
    assert_eq!(
        walked.times,
        [
            date(2026, 1, 1).at(0, 0, 1, 0),
            date(2026, 1, 1).at(0, 0, 2, 0),
            date(2026, 1, 1).at(0, 0, 3, 0)
        ]
    );
    assert!(walked.cut_short);
    // A rule of days lays out each time of day it names: 2 hours by 3
    // minutes by 1 second.
    let mut days = Budget::new();
    walk_within(
        &rule("FREQ=DAILY;BYHOUR=9,10;BYMINUTE=0,1,2;COUNT=1"),
        date(2026, 1, 1).at(9, 0, 0, 0),
        &ends,
        &mut days,
    );
    assert_eq!(days.steps, MOST_STEPS_OF_AN_EXPANSION - 6 - 1);
    // One step short of its six, none is laid out and no day examined.
    let mut five = Budget {
        times: 100,
        steps: 5,
    };
    let unlaid = walk_within(
        &rule("FREQ=DAILY;BYHOUR=9,10;BYMINUTE=0,1,2;COUNT=1"),
        date(2026, 1, 1).at(9, 0, 0, 0),
        &ends,
        &mut five,
    );
    assert!(unlaid.cut_short);
    assert_eq!(unlaid.offered, 0);
    assert_eq!(five.steps, 5);
}

#[test]
fn the_budget_of_an_expansion_is_its_two_bounds() {
    assert_eq!(
        Budget::new(),
        Budget {
            times: MOST_TIMES_OF_AN_EXPANSION,
            steps: MOST_STEPS_OF_AN_EXPANSION
        }
    );
    assert_eq!(MOST_STEPS_OF_AN_EXPANSION, CYCLE * 32);
}

#[test]
fn a_budget_gives_a_time_or_steps_while_it_has_them() {
    let mut budget = Budget { times: 1, steps: 2 };
    assert!(budget.names());
    assert!(!budget.names());
    assert!(!budget.takes(3));
    assert!(budget.takes(2));
    assert!(!budget.takes(1));
    assert!(budget.takes(0));
    assert_eq!(budget, Budget { times: 0, steps: 0 });
}

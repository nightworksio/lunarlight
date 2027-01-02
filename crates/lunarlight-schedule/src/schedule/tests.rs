use jiff::Timestamp;
use jiff::tz::TimeZone;
use lunarlight_testkit::StoppedClock;

use super::Schedule;
use crate::cron::Cron;

fn schedule(text: &str, zone: &str) -> Schedule {
    Schedule::new(Cron::parse(text).unwrap(), TimeZone::get(zone).unwrap())
}

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn fires(schedule: &Schedule, after: &str, count: usize) -> Vec<String> {
    schedule
        .fires(utc(after))
        .take(count)
        .map(|at| at.to_string())
        .collect()
}

#[test]
fn the_next_time_is_strictly_after_the_one_asked_about() {
    let hourly = schedule("@hourly", "UTC");
    assert_eq!(
        hourly.next_after(utc("2026-01-15T00:00:00Z")),
        Some(utc("2026-01-15T01:00:00Z"))
    );
    assert_eq!(
        hourly.next_after(utc("2026-01-15T00:59:59.999Z")),
        Some(utc("2026-01-15T01:00:00Z"))
    );
    assert_eq!(
        hourly.next_after(utc("2026-01-15T01:00:00.001Z")),
        Some(utc("2026-01-15T02:00:00Z"))
    );
}

#[test]
fn the_times_are_read_on_the_zones_wall_clock() {
    let four = schedule("0 4 * * *", "Europe/Amsterdam");
    assert_eq!(
        four.next_after(utc("2026-01-15T00:00:00Z")),
        Some(utc("2026-01-15T03:00:00Z"))
    );
    assert_eq!(
        four.next_after(utc("2026-07-15T00:00:00Z")),
        Some(utc("2026-07-15T02:00:00Z"))
    );
}

/// On 29 March 2026 Amsterdam's clocks go from 02:00 to 03:00: a job at
/// 02:30 runs at the jump, and an hourly job runs once there.
#[test]
fn a_time_the_clocks_skip_fires_at_the_jump_and_once() {
    let half_past_two = schedule("30 2 * * *", "Europe/Amsterdam");
    assert_eq!(
        fires(&half_past_two, "2026-03-28T12:00:00Z", 2),
        ["2026-03-29T01:00:00Z", "2026-03-30T00:30:00Z"]
    );
    let every_quarter = schedule("*/15 * * * *", "Europe/Amsterdam");
    assert_eq!(
        fires(&every_quarter, "2026-03-29T00:30:00Z", 4),
        [
            "2026-03-29T00:45:00Z",
            "2026-03-29T01:00:00Z",
            "2026-03-29T01:15:00Z",
            "2026-03-29T01:30:00Z",
        ]
    );
}

/// On 25 October 2026 Amsterdam's clocks go from 03:00 back to 02:00: a job
/// at 02:30 runs once, the first time, and nothing fires in the second pass.
#[test]
fn a_time_the_clocks_repeat_fires_the_first_time_alone() {
    let half_past_two = schedule("30 2 * * *", "Europe/Amsterdam");
    assert_eq!(
        fires(&half_past_two, "2026-10-24T12:00:00Z", 2),
        ["2026-10-25T00:30:00Z", "2026-10-26T01:30:00Z"]
    );
    let hourly = schedule("0 * * * *", "Europe/Amsterdam");
    assert_eq!(
        fires(&hourly, "2026-10-24T23:30:00Z", 3),
        [
            "2026-10-25T00:00:00Z",
            "2026-10-25T02:00:00Z",
            "2026-10-25T03:00:00Z"
        ]
    );
    // Asked from inside the second pass, the next time is after it.
    assert_eq!(
        hourly.next_after(utc("2026-10-25T01:10:00Z")),
        Some(utc("2026-10-25T02:00:00Z"))
    );
    // So it is where minutes of the second pass are named.
    let every_quarter = schedule("*/15 * * * *", "Europe/Amsterdam");
    assert_eq!(
        every_quarter.next_after(utc("2026-10-25T01:10:00Z")),
        Some(utc("2026-10-25T02:00:00Z"))
    );
}

#[test]
fn the_next_time_after_now_is_read_from_the_clock() {
    let clock = StoppedClock::at(utc("2026-01-15T00:00:00Z"));
    assert_eq!(
        schedule("@daily", "UTC").next(&clock),
        Some(utc("2026-01-16T00:00:00Z"))
    );
}

#[test]
fn the_times_end_where_the_wall_clock_does() {
    let daily = schedule("@daily", "UTC");
    // `jiff`'s last instant is 22:00 UTC on 30 December 9999.
    let last = daily.fires(utc("9999-12-29T12:00:00Z"));
    assert_eq!(
        last.map(|at| at.to_string()).collect::<Vec<_>>(),
        ["9999-12-30T00:00:00Z"]
    );
    let mut none = daily.fires(utc("9999-12-30T12:00:00Z"));
    assert_eq!(none.next(), None);
    assert_eq!(none.next(), None);
    assert_eq!(daily.next_after(Timestamp::MAX), None);
    // The minute after the last one begins at no instant, and ends the search.
    for zone in ["UTC", "Asia/Tokyo", "America/New_York"] {
        let minutes = schedule("* * * * *", zone);
        assert_eq!(
            fires(&minutes, "9999-12-30T21:58:00Z", 3),
            ["9999-12-30T21:59:00Z", "9999-12-30T22:00:00Z"],
            "{zone}"
        );
    }
}

#[test]
fn a_schedule_shows_what_it_was_made_of() {
    let made = schedule("@daily", "UTC");
    assert_eq!(made.cron(), &Cron::parse("0 0 * * *").unwrap());
    assert_eq!(made.zone(), &TimeZone::UTC);
}

#[test]
fn the_first_minute_there_is_is_passed_over_where_it_begins_before_any_instant() {
    // The first instant is within a minute that begins before it.
    assert_ne!(Timestamp::MIN.as_second().rem_euclid(60), 0);
    let first = schedule("* * * * *", "UTC").next_after(Timestamp::MIN);
    let second = Timestamp::MIN.as_second();
    let next = second - second.rem_euclid(60) + 60;
    assert_eq!(first.map(Timestamp::as_second), Some(next));
}

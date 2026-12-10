use jiff::Timestamp;
use jiff::civil::date;
use jiff::tz::TimeZone;

use super::{Gap, instant};

fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap()
}

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn a_time_the_clocks_pass_once_is_that_instant() {
    let wall = date(2026, 1, 15).at(4, 0, 0, 0);
    assert_eq!(
        instant(&zone("Europe/Amsterdam"), wall, Gap::Jump),
        Some(utc("2026-01-15T03:00:00Z"))
    );
}

/// The clocks go from 02:00 to 03:00 on 29 March 2026 in Amsterdam: every
/// skipped time happens at the jump, which is 03:00 on the clock.
#[test]
fn a_time_the_clocks_skip_happens_at_the_jump() {
    let amsterdam = zone("Europe/Amsterdam");
    for minute in [0, 30, 59] {
        let wall = date(2026, 3, 29).at(2, minute, 0, 0);
        assert_eq!(
            instant(&amsterdam, wall, Gap::Jump),
            Some(utc("2026-03-29T01:00:00Z"))
        );
    }
    let after = date(2026, 3, 29).at(3, 0, 0, 0);
    assert_eq!(
        instant(&amsterdam, after, Gap::Jump),
        Some(utc("2026-03-29T01:00:00Z"))
    );
}

/// The clocks go from 03:00 back to 02:00 on 25 October 2026 in Amsterdam:
/// every repeated time happens the first time.
#[test]
fn a_time_the_clocks_repeat_happens_the_first_time() {
    let amsterdam = zone("Europe/Amsterdam");
    let wall = date(2026, 10, 25).at(2, 30, 0, 0);
    assert_eq!(
        instant(&amsterdam, wall, Gap::Jump),
        Some(utc("2026-10-25T00:30:00Z"))
    );
}

/// Samoa skipped the whole of 30 December 2011, crossing the date line.
#[test]
fn a_day_the_clocks_skip_happens_at_the_jump() {
    let apia = zone("Pacific/Apia");
    let wall = date(2011, 12, 30).at(12, 0, 0, 0);
    assert_eq!(
        instant(&apia, wall, Gap::Jump),
        Some(utc("2011-12-30T10:00:00Z"))
    );
}

#[test]
fn a_time_past_what_jiff_holds_is_none() {
    // `jiff`'s last instant is 22:00 UTC on 30 December 9999.
    let last = date(9999, 12, 31).at(7, 0, 0, 0);
    assert_eq!(
        instant(&zone("Asia/Tokyo"), last, Gap::Jump),
        Some(utc("9999-12-30T22:00:00Z"))
    );
    assert_eq!(instant(&zone("UTC"), last, Gap::Jump), None);
}

/// Shifted, a skipped time is read with the offset from before the gap, so
/// it is as far past the jump as it is past the gap's start.
#[test]
fn a_time_the_clocks_skip_shifts_by_the_gap() {
    let amsterdam = zone("Europe/Amsterdam");
    for (minute, at) in [
        (0, "2026-03-29T01:00:00Z"),
        (30, "2026-03-29T01:30:00Z"),
        (59, "2026-03-29T01:59:00Z"),
    ] {
        let wall = date(2026, 3, 29).at(2, minute, 0, 0);
        assert_eq!(instant(&amsterdam, wall, Gap::Shift), Some(utc(at)));
    }
    let wall = date(2026, 3, 29).at(2, 30, 15, 0);
    assert_eq!(
        instant(&amsterdam, wall, Gap::Shift),
        Some(utc("2026-03-29T01:30:15Z"))
    );
}

/// The gap's choice changes only what a skipped time stands for: a time the
/// clocks repeat is the first either way, and any other the one instant.
#[test]
fn a_gap_choice_leaves_every_other_time_alone() {
    let amsterdam = zone("Europe/Amsterdam");
    for wall in [
        date(2026, 10, 25).at(2, 30, 0, 0),
        date(2026, 1, 15).at(4, 0, 0, 0),
    ] {
        assert_eq!(
            instant(&amsterdam, wall, Gap::Shift),
            instant(&amsterdam, wall, Gap::Jump)
        );
    }
}

/// Lord Howe's clocks go forward by half an hour, and Samoa skipped a day:
/// shifted, each time moves on by its gap's length.
#[test]
fn a_shift_is_by_the_gap_s_own_length() {
    let wall = date(2025, 10, 5).at(2, 15, 0, 0);
    assert_eq!(
        instant(&zone("Australia/Lord_Howe"), wall, Gap::Shift),
        Some(utc("2025-10-04T15:45:00Z"))
    );
    let wall = date(2011, 12, 30).at(12, 0, 0, 0);
    assert_eq!(
        instant(&zone("Pacific/Apia"), wall, Gap::Shift),
        Some(utc("2011-12-30T22:00:00Z"))
    );
}

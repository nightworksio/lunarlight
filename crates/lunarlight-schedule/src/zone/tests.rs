use jiff::Timestamp;
use jiff::civil::date;
use jiff::tz::TimeZone;

use super::instant;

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
        instant(&zone("Europe/Amsterdam"), wall),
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
        assert_eq!(instant(&amsterdam, wall), Some(utc("2026-03-29T01:00:00Z")));
    }
    let after = date(2026, 3, 29).at(3, 0, 0, 0);
    assert_eq!(
        instant(&amsterdam, after),
        Some(utc("2026-03-29T01:00:00Z"))
    );
}

/// The clocks go from 03:00 back to 02:00 on 25 October 2026 in Amsterdam:
/// every repeated time happens the first time.
#[test]
fn a_time_the_clocks_repeat_happens_the_first_time() {
    let amsterdam = zone("Europe/Amsterdam");
    let wall = date(2026, 10, 25).at(2, 30, 0, 0);
    assert_eq!(instant(&amsterdam, wall), Some(utc("2026-10-25T00:30:00Z")));
}

/// Samoa skipped the whole of 30 December 2011, crossing the date line.
#[test]
fn a_day_the_clocks_skip_happens_at_the_jump() {
    let apia = zone("Pacific/Apia");
    let wall = date(2011, 12, 30).at(12, 0, 0, 0);
    assert_eq!(instant(&apia, wall), Some(utc("2011-12-30T10:00:00Z")));
}

#[test]
fn a_time_past_what_jiff_holds_is_none() {
    // `jiff`'s last instant is 22:00 UTC on 30 December 9999.
    let last = date(9999, 12, 31).at(7, 0, 0, 0);
    assert_eq!(
        instant(&zone("Asia/Tokyo"), last),
        Some(utc("9999-12-30T22:00:00Z"))
    );
    assert_eq!(instant(&zone("UTC"), last), None);
}

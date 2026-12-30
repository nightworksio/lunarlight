use jiff::Timestamp;
use jiff::tz::TimeZone;
use lunarlight_testkit::StoppedClock;

use super::{MOST_BYTES, Quiet};
use crate::error::Error;

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn quiet(text: &str, zone: &str) -> Quiet {
    Quiet::parse(text, TimeZone::get(zone).unwrap()).unwrap()
}

/// 2026-01-15, at `hour` UTC: deep winter, so a northern zone is on standard
/// time.
fn winter(hour: i64) -> Timestamp {
    utc("2026-01-15T00:00:00Z")
        .checked_add(jiff::SignedDuration::from_hours(hour))
        .unwrap()
}

#[test]
fn a_window_reads_as_two_times_of_day() {
    let read = quiet("22:00-07:00", "UTC");
    assert_eq!((read.from(), read.to()), (22 * 60, 7 * 60));
    assert_eq!(read.zone(), &TimeZone::UTC);
    assert_eq!(read.to_string(), "22:00-07:00");
    assert_eq!(quiet("7:05-9:30", "UTC").to_string(), "07:05-09:30");
}

#[test]
fn a_window_may_be_written_with_spaces_around_its_times() {
    assert_eq!(
        quiet(" \t09:30 - 17:45  ", "UTC").to_string(),
        "09:30-17:45"
    );
}

/// Guessing here means silence in the wrong hours, so anything unreadable is
/// no window rather than an approximation of one.
#[test]
fn anything_that_does_not_read_as_a_window_is_no_window() {
    for (text, error) in [
        ("", Error::Window),
        ("22:00", Error::Window),
        ("22-07", Error::Window),
        ("ten-eleven", Error::Window),
        ("22:0-07:00", Error::Window),
        ("022:00-07:00", Error::Window),
        ("+2:00-07:00", Error::Window),
        ("22:00-07:00-08:00", Error::Window),
        ("25:00-07:00", Error::Time),
        ("22:60-07:00", Error::Time),
        ("24:00-07:00", Error::Time),
    ] {
        assert_eq!(Quiet::parse(text, TimeZone::UTC), Err(error), "{text:?}");
    }
    let long = format!("22:00-07:00{}", " ".repeat(MOST_BYTES));
    assert_eq!(
        Quiet::parse(&long, TimeZone::UTC),
        Err(Error::TooLong { limit: MOST_BYTES })
    );
}

/// A window with no width would read as active while muting nothing.
#[test]
fn a_window_with_no_width_is_no_window() {
    assert_eq!(
        Quiet::parse("22:00-22:00", TimeZone::UTC),
        Err(Error::NoWidth)
    );
}

#[test]
fn a_daytime_window_holds_between_its_ends() {
    let window = quiet("09:00-17:00", "UTC");
    assert!(window.holds(winter(9)), "at nine");
    assert!(window.holds(winter(16)), "at four");
    assert!(!window.holds(winter(8)), "before it");
    assert!(!window.holds(winter(17)), "at its end");
    assert_eq!(window.ends(winter(10)), Some(winter(17)));
    assert_eq!(window.ends(winter(18)), None);
    let next = window.stretch(winter(18)).unwrap();
    assert_eq!((next.start(), next.end()), (winter(33), winter(41)));
}

/// A stretch is asked of itself, as well as through its window, which only
/// ever asks it of an instant before its end.
#[test]
fn a_stretch_holds_its_start_and_not_its_end() {
    let stretch = quiet("22:00-07:00", "UTC").stretch(winter(12)).unwrap();
    assert!(stretch.holds(stretch.start()), "its start");
    assert!(!stretch.holds(stretch.end()), "its end");
}

/// The ordinary case, and the one a naive comparison gets backwards.
#[test]
fn a_window_across_midnight_is_one_window_and_not_seventeen_hours() {
    let window = quiet("22:00-07:00", "UTC");
    assert!(window.holds(winter(23)), "late evening");
    assert!(window.holds(winter(3)), "small hours");
    assert!(!window.holds(winter(12)), "the middle of the day");
    assert!(!window.holds(winter(7)), "at its end");
    assert_eq!(window.ends(winter(23)), Some(winter(31)));
    assert_eq!(window.ends(winter(3)), Some(winter(7)));
}

/// The whole reason the zone is read rather than assumed: the same instant
/// is a different hour in two places, and the window belongs to the
/// household.
#[test]
fn the_same_instant_falls_differently_in_two_zones() {
    // 21:30 UTC is 22:30 in Amsterdam in winter: inside there, outside here.
    let evening = utc("2026-01-15T21:30:00Z");
    assert!(quiet("22:00-07:00", "Europe/Amsterdam").holds(evening));
    assert!(!quiet("22:00-07:00", "UTC").holds(evening));
}

#[test]
fn whether_it_holds_now_is_read_from_the_clock() {
    let window = quiet("22:00-07:00", "UTC");
    assert!(window.holds_now(&StoppedClock::at(winter(23))));
    assert!(!window.holds_now(&StoppedClock::at(winter(12))));
}

/// On 29 March 2026 Amsterdam's clocks go from 02:00 to 03:00, and on 25
/// October from 03:00 back to 02:00. A window that starts or ends in either
/// hour is one stretch of time that night.
#[test]
fn a_window_is_one_stretch_on_the_nights_the_clocks_change() {
    let window = quiet("22:00-02:30", "Europe/Amsterdam");
    let spring = window.stretch(utc("2026-03-28T22:00:00Z")).unwrap();
    assert_eq!(spring.start(), utc("2026-03-28T21:00:00Z"));
    assert_eq!(spring.end(), utc("2026-03-29T01:00:00Z"));
    let autumn = window.stretch(utc("2026-10-24T22:00:00Z")).unwrap();
    assert_eq!(autumn.end(), utc("2026-10-25T00:30:00Z"));
    // The second 02:10 is after the stretch ended.
    assert!(!window.holds(utc("2026-10-25T01:10:00Z")));

    let starting = quiet("02:30-07:00", "Europe/Amsterdam");
    let spring = starting.stretch(utc("2026-03-28T12:00:00Z")).unwrap();
    assert_eq!(spring.start(), utc("2026-03-29T01:00:00Z"));
    assert_eq!(spring.end(), utc("2026-03-29T05:00:00Z"));
}

/// A window wholly inside the hour the clocks skip has no stretch that night.
#[test]
fn a_window_the_clocks_skip_whole_is_passed_over() {
    let window = quiet("02:10-02:40", "Europe/Amsterdam");
    let next = window.stretch(utc("2026-03-28T12:00:00Z")).unwrap();
    assert_eq!(next.start(), utc("2026-03-30T00:10:00Z"));
    assert!(!window.holds(utc("2026-03-29T01:00:00Z")));
}

/// Samoa skipped 30 December 2011, going from UTC-10 to UTC+14: once the
/// 29th's stretch has ended, the next is the 31st's, two days on.
#[test]
fn a_day_the_clocks_skip_is_passed_over_for_the_day_after() {
    let window = quiet("10:00-11:00", "Pacific/Apia");
    let next = window.stretch(utc("2011-12-29T22:00:00Z")).unwrap();
    assert_eq!(next.start(), utc("2011-12-30T20:00:00Z"));
    assert_eq!(next.end(), utc("2011-12-30T21:00:00Z"));
}

/// Alaska went from Russia's side of the date line to America's in
/// October 1867, and lived a day twice. On the second time round the 18th,
/// the stretch of the 19th was had the first time, so the next is the
/// 20th's, two days on.
#[test]
fn a_day_the_clocks_repeat_is_passed_over_for_the_day_after() {
    let window = quiet("00:00-01:00", "America/Adak");
    let next = window.stretch(utc("1867-10-19T00:32:00Z")).unwrap();
    assert_eq!(next.start(), utc("1867-10-20T11:46:38Z"));
    assert_eq!(next.end(), utc("1867-10-20T12:46:38Z"));
}

/// Days are looked for two on, and no further: in a zone made to skip two
/// days at once, which no zone of the time zone database does, the stretch
/// three days on is not found from before them, and is from after them.
#[test]
fn a_stretch_three_days_on_is_not_looked_for() {
    let zone = TimeZone::posix("<-24>24<+24>-24,J100/0,J300/0").unwrap();
    let window = Quiet::parse("10:00-11:00", zone).unwrap();
    // From noon on 9 April 2030, the 10th and the 11th are skipped.
    assert_eq!(window.stretch(utc("2030-04-10T12:00:00Z")), None);
    let next = window.stretch(utc("2030-04-11T00:00:00Z")).unwrap();
    assert_eq!(next.start(), utc("2030-04-11T10:00:00Z"));
    assert_eq!(next.end(), utc("2030-04-11T11:00:00Z"));
}

#[test]
fn there_is_no_stretch_past_the_year_9999() {
    let window = quiet("22:00-07:00", "UTC");
    assert_eq!(window.stretch(utc("9999-12-30T08:00:00Z")), None);
    // Two days on from the 30th is past the calendar, and the stretch of
    // the 30th is still found.
    let late = quiet("00:00-07:00", "UTC")
        .stretch(utc("9999-12-30T03:00:00Z"))
        .unwrap();
    assert_eq!(late.start(), utc("9999-12-30T00:00:00Z"));
    // The day before `jiff`'s first instant has no stretch it can hold.
    let first = window.stretch(Timestamp::MIN).unwrap();
    assert_eq!(first.start(), utc("-009999-01-02T22:00:00Z"));
}

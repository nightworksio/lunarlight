use jiff::Timestamp;
use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use lunarlight_testkit::StoppedClock;

use super::{Days, MOST_BYTES, Part, Weekly};
use crate::error::Error;

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn days(text: &str) -> Days {
    Days::parse(text).unwrap()
}

fn weekly(text: &str, zone: &str) -> Weekly {
    Weekly::parse(text, TimeZone::get(zone).unwrap()).unwrap()
}

/// The stretch `window` answers for `at`, as its start and end.
fn stretch(window: &Weekly, at: &str) -> (Timestamp, Timestamp) {
    let stretch = window.stretch(utc(at)).unwrap();
    (stretch.start(), stretch.end())
}

#[test]
fn days_are_named_alone_or_as_ranges_in_any_case() {
    use Weekday::{Friday, Monday, Saturday, Sunday, Thursday, Tuesday, Wednesday};
    assert_eq!(
        days("Mon-Fri"),
        Days::of([Monday, Tuesday, Wednesday, Thursday, Friday])
    );
    assert_eq!(days("sat,SUN"), Days::of([Saturday, Sunday]));
    assert_eq!(days("Tue"), Days::of([Tuesday]));
    assert_eq!(days("Mon-Mon"), Days::of([Monday]));
    assert_eq!(days("Mon,Mon,Wed"), Days::of([Monday, Wednesday]));
    assert_eq!(days("Mon-Sun"), Days::EVERY);
}

/// A week is a circle, so a range may run past Sunday.
#[test]
fn a_range_runs_past_sunday_as_a_week_does() {
    use Weekday::{Friday, Monday, Saturday, Sunday};
    assert_eq!(
        days("Fri-Mon"),
        Days::of([Friday, Saturday, Sunday, Monday])
    );
    assert_eq!(days("Sun-Sat"), Days::EVERY);
    assert_eq!(days("Tue-Mon"), Days::EVERY);
}

#[test]
fn anything_that_does_not_name_days_is_refused() {
    for text in [
        "",
        "Mon,",
        ",Mon",
        "Monday",
        "Mo",
        "Mon-",
        "-Fri",
        "Mon-Tue-Wed",
        "Mon Tue",
        " Mon",
        "1-5",
        "*",
    ] {
        assert_eq!(Days::parse(text), Err(Error::Days), "{text:?}");
    }
}

#[test]
fn a_set_of_days_says_which_it_holds() {
    let weekend = days("Sat,Sun");
    assert!(weekend.holds(Weekday::Saturday));
    assert!(weekend.holds(Weekday::Sunday));
    assert!(!weekend.holds(Weekday::Friday));
    assert!(!weekend.holds(Weekday::Monday));
    assert!(!weekend.is_empty());
    assert!(Days::NONE.is_empty());
    assert_eq!(Days::default(), Days::NONE);
    assert_eq!(
        weekend.iter().collect::<Vec<_>>(),
        [Weekday::Saturday, Weekday::Sunday]
    );
    assert_eq!(Days::EVERY.iter().count(), 7);
    assert_eq!(Days::of([]), Days::NONE);
    // A day given twice is among them once, not taken back out.
    assert_eq!(
        Days::of([Weekday::Monday, Weekday::Monday]),
        Days::of([Weekday::Monday])
    );
}

#[test]
fn days_are_written_from_monday_with_each_run_as_a_range() {
    for (read, written) in [
        ("Mon-Fri", "Mon-Fri"),
        ("Wed,Mon,Thu", "Mon,Wed-Thu"),
        ("Fri-Mon", "Mon,Fri-Sun"),
        ("Sun-Sat", "Mon-Sun"),
        ("sat,sun", "Sat-Sun"),
        ("Tue", "Tue"),
        ("Mon,Wed,Fri", "Mon,Wed,Fri"),
    ] {
        assert_eq!(days(read).to_string(), written, "{read}");
        assert_eq!(days(written), days(read), "{written} reads again");
    }
    assert_eq!(Days::NONE.to_string(), "");
}

#[test]
fn a_part_is_days_and_a_window_or_the_whole_of_each_day() {
    let nights = Part::parse("Mon-Fri 22:00-07:00").unwrap();
    assert_eq!(nights.days(), days("Mon-Fri"));
    assert_eq!(nights.hours(), Some((22 * 60, 7 * 60)));
    assert_eq!(nights.to_string(), "Mon-Fri 22:00-07:00");
    let weekend = Part::parse("Sat,Sun").unwrap();
    assert_eq!(weekend.days(), days("Sat-Sun"));
    assert_eq!(weekend.hours(), None);
    assert_eq!(weekend.to_string(), "Sat-Sun");
    assert_eq!(
        Part::parse(" \tsat\t7:05 - 9:30 ").unwrap().to_string(),
        "Sat 07:05-09:30"
    );
    assert_eq!(Part::parse("Mon  22:00-07:00").unwrap(), nights_on("Mon"));
}

fn nights_on(text: &str) -> Part {
    Part::between(days(text), 22 * 60, 7 * 60).unwrap()
}

#[test]
fn a_part_that_cannot_be_read_is_refused_with_why() {
    for (text, error) in [
        ("", Error::Days),
        ("Mon,Tue,", Error::Days),
        ("Mon, Tue 22:00-07:00", Error::Days),
        ("Moon 25:00-07:00", Error::Days),
        ("Monday 22:00-07:00", Error::Days),
        ("22:00-07:00", Error::Days),
        ("Mon 22:00", Error::Window),
        ("Mon 22:00-07:00 extra", Error::Window),
        ("Mon 24:00-07:00", Error::Time),
        ("Mon 22:00-22:00", Error::NoWidth),
    ] {
        assert_eq!(Part::parse(text), Err(error), "{text:?}");
    }
    let long = format!("Mon{}", " ".repeat(MOST_BYTES));
    assert_eq!(
        Part::parse(&long),
        Err(Error::TooLong { limit: MOST_BYTES })
    );
    assert!(Part::parse(&long[..MOST_BYTES]).is_ok(), "at the bound");
}

#[test]
fn a_part_is_made_from_days_and_minutes() {
    assert_eq!(Part::whole(Days::NONE), Err(Error::Days));
    assert_eq!(Part::between(Days::NONE, 0, 60), Err(Error::Days));
    assert_eq!(Part::between(Days::EVERY, 1440, 60), Err(Error::Time));
    assert_eq!(Part::between(Days::EVERY, 60, 1440), Err(Error::Time));
    assert_eq!(Part::between(Days::EVERY, 60, 60), Err(Error::NoWidth));
    let last = Part::between(Days::EVERY, 1439, 0).unwrap();
    assert_eq!(last.to_string(), "Mon-Sun 23:59-00:00");
    assert_eq!(Part::whole(Days::EVERY).unwrap().hours(), None);
}

#[test]
fn a_window_is_written_as_its_parts_were_given() {
    let window = weekly("Mon-Fri 22:00-07:00;sat,sun", "UTC");
    assert_eq!(window.to_string(), "Mon-Fri 22:00-07:00; Sat-Sun");
    assert_eq!(window.parts().len(), 2);
    assert_eq!(window.zone(), &TimeZone::UTC);
    let read = Weekly::parse(&window.to_string(), TimeZone::UTC).unwrap();
    assert_eq!(read, window);
}

#[test]
fn a_window_that_cannot_be_read_names_its_first_wrong_part() {
    for (text, error) in [
        ("", Error::Days),
        ("Mon-Fri 22:00-07:00;", Error::Days),
        ("Mon-Fri 22:00-07:00; Sat 25:00-07:00; Moon", Error::Time),
        ("Mon-Fri 22:00-07:00, Sat-Sun", Error::Window),
    ] {
        assert_eq!(Weekly::parse(text, TimeZone::UTC), Err(error), "{text:?}");
    }
    let long = format!("Mon{}", " ".repeat(MOST_BYTES));
    assert_eq!(
        Weekly::parse(&long, TimeZone::UTC),
        Err(Error::TooLong { limit: MOST_BYTES })
    );
}

/// From Friday at 22:00 to Monday's midnight is one stretch: something held
/// back on Saturday is held until Monday, not until Saturday's end.
#[test]
fn parts_that_touch_are_one_stretch() {
    let window = weekly("Mon-Fri 22:00-07:00; Sat-Sun", "UTC");
    let weekend = (utc("2026-01-16T22:00:00Z"), utc("2026-01-19T00:00:00Z"));
    for at in [
        "2026-01-16T22:00:00Z",
        "2026-01-17T06:59:00Z",
        "2026-01-17T07:00:00Z",
        "2026-01-18T12:00:00Z",
        "2026-01-18T23:59:59Z",
    ] {
        assert_eq!(stretch(&window, at), weekend, "{at}");
        assert!(window.holds(utc(at)), "{at}");
        assert_eq!(window.ends(utc(at)), Some(weekend.1), "{at}");
    }
    // Before it, the stretch is the one to come; at its end, the next.
    assert_eq!(stretch(&window, "2026-01-16T12:00:00Z"), weekend);
    assert!(!window.holds(utc("2026-01-16T12:00:00Z")));
    assert_eq!(window.ends(utc("2026-01-16T12:00:00Z")), None);
    assert_eq!(
        stretch(&window, "2026-01-19T00:00:00Z"),
        (utc("2026-01-19T22:00:00Z"), utc("2026-01-20T07:00:00Z"))
    );
    assert!(!window.holds(utc("2026-01-19T00:00:00Z")));
}

#[test]
fn parts_that_overlap_are_one_stretch_as_long_as_both() {
    let window = weekly("Mon 09:00-12:00; Mon 11:00-17:00; Mon 10:00-11:00", "UTC");
    assert_eq!(
        stretch(&window, "2026-01-12T10:00:00Z"),
        (utc("2026-01-12T09:00:00Z"), utc("2026-01-12T17:00:00Z"))
    );
}

#[test]
fn parts_a_minute_apart_are_two_stretches() {
    let window = weekly("Mon 09:00-12:00; Mon 12:01-17:00", "UTC");
    assert_eq!(
        stretch(&window, "2026-01-12T10:00:00Z"),
        (utc("2026-01-12T09:00:00Z"), utc("2026-01-12T12:00:00Z"))
    );
    assert!(!window.holds(utc("2026-01-12T12:00:30Z")));
    assert_eq!(
        stretch(&window, "2026-01-12T12:00:30Z"),
        (utc("2026-01-12T12:01:00Z"), utc("2026-01-12T17:00:00Z"))
    );
}

/// A part belongs to the day it starts on, so Sunday's night runs into
/// Monday, and Monday's whole day after it.
#[test]
fn a_stretch_runs_on_past_the_end_of_the_week() {
    let window = weekly("Mon; Sun 22:00-07:00", "UTC");
    let joined = (utc("2026-01-18T22:00:00Z"), utc("2026-01-20T00:00:00Z"));
    assert_eq!(stretch(&window, "2026-01-19T12:00:00Z"), joined);
    assert_eq!(stretch(&window, "2026-01-18T23:00:00Z"), joined);
    assert_eq!(stretch(&window, "2026-01-17T12:00:00Z"), joined);
    assert!(!window.holds(utc("2026-01-18T21:59:59Z")));
    let touching = weekly("Mon; Sun 22:00-00:00", "UTC");
    assert_eq!(stretch(&touching, "2026-01-19T12:00:00Z"), joined);
}

/// Sunday's night is Sunday's: Monday's small hours belong to no part of a
/// window kept from Monday to Friday.
#[test]
fn a_night_is_kept_on_the_day_it_starts() {
    let window = weekly("Fri 22:00-07:00", "UTC");
    assert!(
        window.holds(utc("2026-01-17T06:00:00Z")),
        "Saturday morning"
    );
    assert!(!window.holds(utc("2026-01-16T06:00:00Z")), "Friday morning");
    assert_eq!(
        stretch(&window, "2026-01-17T07:00:00Z"),
        (utc("2026-01-23T22:00:00Z"), utc("2026-01-24T07:00:00Z"))
    );
}

#[test]
fn a_window_of_every_minute_of_the_week_is_refused() {
    for text in [
        "Mon-Sun",
        "Fri-Thu",
        "Mon-Sun 00:00-12:00; Mon-Sun 12:00-00:00",
        // Joined only across the end of the week.
        "Mon 06:00-23:00; Tue-Sun; Sun 23:00-06:00; Mon 22:00-02:00",
        "Sun 12:00-00:00; Mon-Sat; Sun 00:00-12:00",
    ] {
        assert_eq!(
            Weekly::parse(text, TimeZone::UTC),
            Err(Error::Always),
            "{text}"
        );
    }
}

/// A minute of the week outside it is enough for a stretch to end.
#[test]
fn a_window_of_all_but_a_minute_ends_at_that_minute() {
    let window = weekly(
        "Mon 06:00-23:00; Tue-Sun; Sun 23:00-06:00; Mon 22:00-23:59",
        "UTC",
    );
    assert!(!window.holds(utc("2026-01-19T23:59:30Z")));
    assert_eq!(
        stretch(&window, "2026-01-19T23:59:30Z"),
        (utc("2026-01-20T00:00:00Z"), utc("2026-01-26T23:59:00Z"))
    );
    assert_eq!(
        stretch(&window, "2026-01-19T12:00:00Z"),
        (utc("2026-01-13T00:00:00Z"), utc("2026-01-19T23:59:00Z"))
    );
}

#[test]
fn a_window_of_no_part_holds_nothing() {
    let window = Weekly::new([], TimeZone::UTC).unwrap();
    assert_eq!(window.stretch(utc("2026-01-19T12:00:00Z")), None);
    assert!(!window.holds(utc("2026-01-19T12:00:00Z")));
    assert_eq!(window.ends(utc("2026-01-19T12:00:00Z")), None);
    assert_eq!(window.to_string(), "");
}

#[test]
fn whether_it_holds_now_is_read_from_the_clock() {
    let window = weekly("Sat-Sun", "UTC");
    assert!(window.holds_now(&StoppedClock::at(utc("2026-01-17T12:00:00Z"))));
    assert!(!window.holds_now(&StoppedClock::at(utc("2026-01-16T12:00:00Z"))));
}

/// On 29 March 2026, a Sunday, Amsterdam's clocks go from 02:00 to 03:00.
/// Saturday's part ends at 02:10 and Sunday's starts at 02:40, and both are
/// skipped that night: they are one stretch then, and two a week on.
#[test]
fn parts_the_clocks_bring_together_are_one_stretch() {
    let window = weekly("Sat 22:00-02:10; Sun 02:40-08:00", "Europe/Amsterdam");
    let spring = (utc("2026-03-28T21:00:00Z"), utc("2026-03-29T06:00:00Z"));
    assert_eq!(stretch(&window, "2026-03-28T22:00:00Z"), spring);
    assert_eq!(stretch(&window, "2026-03-29T03:00:00Z"), spring);
    assert_eq!(
        stretch(&window, "2026-04-04T22:00:00Z"),
        (utc("2026-04-04T20:00:00Z"), utc("2026-04-05T00:10:00Z"))
    );
    assert_eq!(
        stretch(&window, "2026-04-05T00:20:00Z"),
        (utc("2026-04-05T00:40:00Z"), utc("2026-04-05T06:00:00Z"))
    );
}

/// On 25 October 2026, a Sunday, Amsterdam's clocks go from 03:00 back to
/// 02:00, so the weekend's two days are 49 hours long.
#[test]
fn a_whole_day_is_as_long_as_the_clocks_make_it() {
    let window = weekly("Sat-Sun", "Europe/Amsterdam");
    let weekend = (utc("2026-10-23T22:00:00Z"), utc("2026-10-25T23:00:00Z"));
    assert_eq!(stretch(&window, "2026-10-25T01:30:00Z"), weekend);
    assert_eq!(
        weekend.1.duration_since(weekend.0),
        jiff::SignedDuration::from_hours(49)
    );
}

/// A part wholly in the hour the clocks skip has no stretch that week.
#[test]
fn a_part_the_clocks_skip_whole_is_passed_over() {
    let window = weekly("Sun 02:10-02:40", "Europe/Amsterdam");
    assert_eq!(
        stretch(&window, "2026-03-28T12:00:00Z"),
        (utc("2026-04-05T00:10:00Z"), utc("2026-04-05T00:40:00Z"))
    );
    assert!(!window.holds(utc("2026-03-29T01:00:00Z")));
}

/// A week but for a minute on Sunday, 02:30, which is skipped on 29 March
/// 2026, when Amsterdam's clocks go from 02:00 to 03:00: the weeks either
/// side are one stretch, found whole from the last day of the second, two
/// weeks on from its start.
#[test]
fn a_stretch_the_clocks_join_starts_two_weeks_back() {
    let window = weekly(
        "Sun 02:31-00:00; Mon-Sat; Sun 00:00-02:30",
        "Europe/Amsterdam",
    );
    let joined = (utc("2026-03-22T01:31:00Z"), utc("2026-04-05T00:30:00Z"));
    assert_eq!(stretch(&window, "2026-03-23T12:00:00Z"), joined);
    assert_eq!(stretch(&window, "2026-04-04T23:00:00Z"), joined);
}

/// A zone made by hand, as the time zone database's files are written: UTC,
/// and an hour ahead from the first instant of each of `summers` to the
/// second.
fn made(summers: &[(&str, &str)]) -> TimeZone {
    let header = |changes: usize, kinds: u32| {
        let mut header = b"TZif2".to_vec();
        header.extend([0; 15]);
        let changes = u32::try_from(changes).unwrap();
        for count in [0, 0, 0, changes, kinds, 1] {
            header.extend(count.to_be_bytes());
        }
        header
    };
    // The first block, of 32-bit times, which a reader of the second skips:
    // no change, and one kind of time, UTC, with an empty name.
    let mut file = header(0, 1);
    file.extend([0; 7]);
    // Each change, as the second it is at and the kind of time from then.
    let changes: Vec<(i64, u8)> = summers
        .iter()
        .flat_map(|(start, end)| [(utc(start).as_second(), 1), (utc(end).as_second(), 0)])
        .collect();
    file.extend(header(changes.len(), 2));
    for (second, _) in &changes {
        file.extend(second.to_be_bytes());
    }
    file.extend(changes.iter().map(|(_, kind)| kind));
    // UTC, and an hour ahead of it, both with the empty name.
    file.extend([0, 0, 0, 0, 0, 0, 0, 0, 0x0e, 0x10, 1, 0, 0]);
    file.extend(b"\n\n");
    TimeZone::tzif("Made", &file).unwrap()
}

/// Runs are looked for two weeks back, and no further. In a zone made to
/// skip the same minute of two Sundays a week apart, which no zone of the
/// time zone database does, three weeks are one stretch. From the second
/// of those Sundays it is found whole; from the Monday after, two weeks and
/// a day on from its start, it is found from the first skipped minute on.
#[test]
fn a_stretch_is_looked_for_two_weeks_back() {
    let zone = made(&[
        ("2030-03-03T02:00:00Z", "2030-03-06T02:00:00Z"),
        ("2030-03-10T02:00:00Z", "2030-03-13T02:00:00Z"),
    ]);
    let window = Weekly::parse("Sun 02:31-00:00; Mon-Sat; Sun 00:00-02:30", zone).unwrap();
    let end = utc("2030-03-17T02:30:00Z");
    assert_eq!(
        stretch(&window, "2030-03-10T11:00:00Z"),
        (utc("2030-02-24T02:31:00Z"), end)
    );
    assert_eq!(
        stretch(&window, "2030-03-11T11:00:00Z"),
        (utc("2030-03-03T02:00:00Z"), end)
    );
}

/// Samoa skipped 30 December 2011, a Friday, going from UTC-10 to UTC+14:
/// once a Friday's stretch has ended, the next is two weeks on.
#[test]
fn a_part_the_clocks_skip_whole_is_passed_over_for_the_one_a_week_on() {
    let window = weekly("Fri 10:00-11:00", "Pacific/Apia");
    assert_eq!(
        stretch(&window, "2011-12-23T22:00:00Z"),
        (utc("2012-01-05T20:00:00Z"), utc("2012-01-05T21:00:00Z"))
    );
}

/// Runs are looked for two weeks on, and no further. A zone made to put
/// its clocks back a day at noon on Thursday 11 April 2030, and forward a
/// day at noon on the next Wednesday, which no zone of the time zone
/// database does, has Thursday's hour the first time round, and skips the
/// next Thursday's. The hour of the 25th is found from Thursday morning,
/// two weeks on, and not from the Wednesday afternoon lived again after it,
/// two weeks and a day on.
#[test]
fn a_stretch_is_looked_for_two_weeks_on() {
    let zone = TimeZone::posix("<-12>12<+12>-12,J107/12,J100/36").unwrap();
    let window = Weekly::parse("Thu 00:00-01:00", zone).unwrap();
    assert_eq!(
        stretch(&window, "2030-04-10T23:00:00Z"),
        (utc("2030-04-24T12:00:00Z"), utc("2030-04-24T13:00:00Z"))
    );
    assert_eq!(window.stretch(utc("2030-04-11T00:30:00Z")), None);
}

#[test]
fn there_is_no_stretch_past_the_year_9999() {
    let window = weekly("Mon-Sun 22:00-07:00", "UTC");
    assert_eq!(window.stretch(utc("9999-12-30T08:00:00Z")), None);
    let first = window.stretch(Timestamp::MIN).unwrap();
    assert_eq!(first.start(), utc("-009999-01-02T22:00:00Z"));
}

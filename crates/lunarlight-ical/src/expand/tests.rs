use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::{Calendar, Limits, MOST_OCCURRENCES, When, Window};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn calendar(lines: &[&str]) -> Calendar {
    let mut text = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//T//T//EN\r\n");
    for line in lines {
        text.push_str(line);
        text.push_str("\r\n");
    }
    text.push_str("END:VCALENDAR\r\n");
    Calendar::read(text.as_bytes(), Limits::new()).unwrap()
}

fn event(lines: &[&str]) -> Calendar {
    let mut all = vec![
        "BEGIN:VEVENT",
        "UID:a@example.com",
        "DTSTAMP:20260101T000000Z",
    ];
    all.extend_from_slice(lines);
    all.push("END:VEVENT");
    calendar(&all)
}

fn database(name: &str) -> Option<TimeZone> {
    TimeZone::get(name).ok()
}

fn starts(calendar: &Calendar, from: &str, until: &str) -> Vec<String> {
    let expansion = calendar
        .occurrences(&Window::new(at(from), at(until)), database)
        .unwrap();
    expansion
        .occurrences()
        .iter()
        .map(|occurrence| occurrence.starts().to_string())
        .collect()
}

#[test]
fn a_daily_rule_with_a_count_is_its_count_of_days() {
    let calendar = event(&[
        "DTSTART;TZID=America/New_York:19970902T090000",
        "RRULE:FREQ=DAILY;COUNT=10",
    ]);
    let found = starts(&calendar, "1997-01-01T00:00:00Z", "1998-01-01T00:00:00Z");
    assert_eq!(found.len(), 10);
    assert_eq!(found[0], "1997-09-02T13:00:00Z");
    assert_eq!(found[9], "1997-09-11T13:00:00Z");
}

#[test]
fn a_weekly_meeting_stays_at_nine_across_the_change_of_the_clocks() {
    let calendar = event(&[
        "DTSTART;TZID=Europe/Amsterdam:20261019T090000",
        "DURATION:PT1H",
        "RRULE:FREQ=WEEKLY",
    ]);
    let found = starts(&calendar, "2026-10-19T00:00:00Z", "2026-11-03T00:00:00Z");
    assert_eq!(
        found,
        [
            "2026-10-19T07:00:00Z",
            "2026-10-26T08:00:00Z",
            "2026-11-02T08:00:00Z"
        ]
    );
}

#[test]
fn the_thirtieth_of_february_ends_at_the_bound_of_work() {
    let calendar = event(&[
        "DTSTART;VALUE=DATE:20260101",
        "RRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
    ]);
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2027-01-01T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database).unwrap();
    assert_eq!(expansion.occurrences().len(), 1);
    assert!(!expansion.cut_short());
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("9999-01-01T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database).unwrap();
    assert!(expansion.cut_short());
    let counted = event(&["DTSTART:20260101T000000Z", "RRULE:FREQ=SECONDLY"]);
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2027-01-01T00:00:00Z"));
    let expansion = counted.occurrences(&window, database).unwrap();
    assert!(expansion.cut_short());
    assert!(expansion.occurrences().len() <= MOST_OCCURRENCES);
    assert_eq!(
        expansion.occurrences()[0].start(),
        &When::Utc(at("2026-01-01T00:00:00Z"))
    );
}

#[test]
fn an_occurrence_says_when_and_of_which_event() {
    let calendar = event(&[
        "DTSTART;TZID=Europe/Amsterdam:20260105T090000",
        "DURATION:PT1H",
        "RRULE:FREQ=DAILY;COUNT=2",
        "SUMMARY:Standup",
    ]);
    let window = Window::new(at("2026-01-05T00:00:00Z"), at("2026-01-06T00:00:00Z"))
        .floating(TimeZone::get("Asia/Tokyo").unwrap());
    assert_eq!(window.from(), at("2026-01-05T00:00:00Z"));
    assert_eq!(window.until(), at("2026-01-06T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database).unwrap();
    let [occurrence] = expansion.occurrences() else {
        panic!("one occurrence");
    };
    assert_eq!(occurrence.event().summary(), Some("Standup"));
    assert_eq!(occurrence.starts(), at("2026-01-05T08:00:00Z"));
    assert_eq!(occurrence.ends(), at("2026-01-05T09:00:00Z"));
    assert_eq!(occurrence.recurrence_id(), Some(occurrence.start()));
    assert!(matches!(occurrence.end(), When::Zoned { zone, .. } if zone == "Europe/Amsterdam"));
}

#[test]
fn a_zone_neither_knows_is_refused_on_the_line_that_names_it() {
    let calendar = event(&["SUMMARY:x", "DTSTART;TZID=Nowhere:20260105T090000"]);
    let window = Window::new(at("2026-01-05T00:00:00Z"), at("2026-01-06T00:00:00Z"));
    let error = calendar.occurrences(&window, |_| None).unwrap_err();
    assert_eq!((error.kind(), error.line()), ("zone", Some(8)));
}

#[test]
fn a_time_past_the_last_instant_is_none_and_an_end_there_ends_it_at_its_start() {
    // The last instant is 9999-12-30T22:00:00Z, so no wall clock of the
    // last day of the year 9999 read in UTC is one.
    let ends_past = event(&["DTSTART:99991230T000000", "DTEND:99991231T120000"]);
    let expansion = ends_past
        .occurrences(
            &Window::new(at("9999-12-29T00:00:00Z"), Timestamp::MAX),
            database,
        )
        .unwrap();
    let occurrence = &expansion.occurrences()[0];
    assert_eq!(expansion.occurrences().len(), 1);
    assert_eq!(occurrence.starts(), at("9999-12-30T00:00:00Z"));
    assert_eq!(occurrence.ends(), occurrence.starts());
    let starts_past = event(&["DTSTART:99991231T000000"]);
    assert_eq!(
        starts(&starts_past, "9999-12-29T00:00:00Z", "9999-12-30T22:00:00Z"),
        Vec::<String>::new()
    );
}

#[test]
fn an_override_of_an_event_that_does_not_recur_is_answered_beside_it() {
    let calendar = calendar(&[
        "BEGIN:VEVENT",
        "UID:a",
        "DTSTART:20261224T090000Z",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:a",
        "RECURRENCE-ID:20261225T090000Z",
        "DTSTART:20261225T100000Z",
        "END:VEVENT",
    ]);
    assert_eq!(
        starts(&calendar, "2026-12-24T00:00:00Z", "2026-12-26T00:00:00Z"),
        ["2026-12-24T09:00:00Z", "2026-12-25T10:00:00Z"]
    );
}

#[test]
fn an_rdate_or_an_override_past_the_last_instant_is_passed_over() {
    let calendar = calendar(&[
        "BEGIN:VEVENT",
        "UID:a",
        "DTSTART:20261224T090000",
        "RRULE:FREQ=DAILY;COUNT=2",
        "RDATE:99991231T000000",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:a",
        "RECURRENCE-ID:99991231T000000",
        "DTSTART:20261226T090000",
        "END:VEVENT",
    ]);
    assert_eq!(
        starts(&calendar, "2026-12-24T00:00:00Z", "2026-12-27T00:00:00Z"),
        ["2026-12-24T09:00:00Z", "2026-12-25T09:00:00Z"]
    );
}

#[test]
fn a_time_an_override_moves_past_the_last_instant_is_passed_over() {
    let calendar = calendar(&[
        "BEGIN:VEVENT",
        "UID:a",
        "DTSTART:99991201T000000Z",
        "RRULE:FREQ=DAILY",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:a",
        "RECURRENCE-ID;RANGE=THISANDFUTURE:99991201T000000Z",
        "DTSTART:99991229T000000Z",
        "END:VEVENT",
    ]);
    assert_eq!(
        starts(&calendar, "9999-12-01T00:00:00Z", "9999-12-30T22:00:00Z"),
        ["9999-12-29T00:00:00Z", "9999-12-30T00:00:00Z"]
    );
}

#[test]
fn a_time_that_ends_before_it_starts_lasts_nothing() {
    for lines in [
        ["DTSTART;VALUE=DATE:20261224", "DTEND;VALUE=DATE:20261223"],
        ["DTSTART:20261224T090000", "DURATION:-PT1H"],
        ["DTSTART:20261224T090000Z", "DTEND:20261224T080000Z"],
    ] {
        let calendar = event(&lines);
        let expansion = calendar
            .occurrences(
                &Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-25T00:00:00Z")),
                database,
            )
            .unwrap();
        let occurrence = &expansion.occurrences()[0];
        assert_eq!(occurrence.ends(), occurrence.starts(), "{lines:?}");
    }
}

#[test]
fn the_second_before_an_instant_is_the_last_whole_one_short_of_it() {
    let second_before = |text: &str| super::second_before(at(text));
    assert_eq!(second_before("1970-01-01T00:00:10Z"), 9);
    assert_eq!(second_before("1970-01-01T00:00:10.5Z"), 10);
    assert_eq!(second_before("1969-12-31T23:59:50Z"), -11);
    assert_eq!(second_before("1969-12-31T23:59:49.5Z"), -11);
}

#[test]
fn as_many_occurrences_as_an_expansion_answers_are_not_cut_short() {
    let half = MOST_OCCURRENCES / 2;
    let rule = format!("RRULE:FREQ=MINUTELY;COUNT={half}");
    let calendar = calendar(&[
        "BEGIN:VEVENT",
        "UID:a",
        "DTSTART:20260101T000000Z",
        &rule,
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:b",
        "DTSTART:20260201T000000Z",
        &rule,
        "END:VEVENT",
    ]);
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2027-01-01T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database).unwrap();
    assert_eq!(expansion.occurrences().len(), MOST_OCCURRENCES);
    assert!(!expansion.cut_short());
}

#[test]
fn a_day_long_event_lasts_to_the_next_day_on_the_clock_across_a_change() {
    // The clocks in Amsterdam go forward on the 29th of March 2026, so the
    // 28th lasts 24 hours and the 29th 23: each time lasts the days it
    // spans, not the seconds the first one took.
    let calendar = event(&[
        "DTSTART;VALUE=DATE:20260328",
        "DTEND;VALUE=DATE:20260329",
        "RRULE:FREQ=DAILY;COUNT=2",
    ]);
    let window = Window::new(at("2026-03-27T00:00:00Z"), at("2026-03-31T00:00:00Z"))
        .floating(TimeZone::get("Europe/Amsterdam").unwrap());
    let expansion = calendar.occurrences(&window, database).unwrap();
    let ends: Vec<String> = expansion
        .occurrences()
        .iter()
        .map(|occurrence| occurrence.ends().to_string())
        .collect();
    assert_eq!(ends, ["2026-03-28T23:00:00Z", "2026-03-29T22:00:00Z"]);
}

#[test]
fn a_rule_ends_at_an_until_of_a_time_with_no_zone_and_not_at_the_end_of_its_day() {
    let calendar = event(&[
        "DTSTART:20260101T120000",
        "RRULE:FREQ=HOURLY;UNTIL=20260101T130000",
    ]);
    assert_eq!(
        starts(&calendar, "2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z"),
        ["2026-01-01T12:00:00Z", "2026-01-01T13:00:00Z"]
    );
}

#[test]
fn a_rule_ends_at_the_end_of_the_day_of_an_until_that_is_a_date() {
    // A date names the whole of its day, so a time on it is not past it.
    let calendar = event(&["DTSTART:20260101T120000", "RRULE:FREQ=DAILY;UNTIL=20260103"]);
    assert_eq!(
        starts(&calendar, "2026-01-01T00:00:00Z", "2026-01-10T00:00:00Z"),
        [
            "2026-01-01T12:00:00Z",
            "2026-01-02T12:00:00Z",
            "2026-01-03T12:00:00Z"
        ]
    );
}

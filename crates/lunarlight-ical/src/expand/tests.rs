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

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
        .strict()
        .unwrap();
    expansion
        .occurrences()
        .iter()
        .map(|occurrence| occurrence.starts().to_string())
        .collect()
}

/// Amsterdam's clocks as a file defines them, under the name `X`: forward
/// on the last Sunday of March and back on that of October.
const AMSTERDAM: [&str; 15] = [
    "BEGIN:VTIMEZONE",
    "TZID:X",
    "BEGIN:DAYLIGHT",
    "DTSTART:19810329T020000",
    "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU",
    "TZOFFSETFROM:+0100",
    "TZOFFSETTO:+0200",
    "END:DAYLIGHT",
    "BEGIN:STANDARD",
    "DTSTART:19961027T030000",
    "RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU",
    "TZOFFSETFROM:+0200",
    "TZOFFSETTO:+0100",
    "END:STANDARD",
    "END:VTIMEZONE",
];

#[test]
fn a_time_ends_by_the_clocks_of_its_end_however_far_past_the_window() {
    // Nine in the morning on 10 April, after the change of 29 March, of a
    // time a window of two days in March holds the start of.
    let start = "DTSTART;TZID=X:20260320T090000";
    let old = "DTSTART;TZID=X:20260101T090000";
    for lines in [
        &[start, "DTEND;TZID=X:20260410T090000"],
        &[start, "DTEND:20260410T070000Z"],
        &[start, "DURATION:P21D"],
        &[
            old,
            "RDATE;VALUE=PERIOD;TZID=X:20260320T090000/20260410T090000",
        ],
        &[old, "RDATE;VALUE=PERIOD;TZID=X:20260320T090000/P21D"],
    ] {
        let all = [&AMSTERDAM[..], &["BEGIN:VEVENT"], lines, &["END:VEVENT"]].concat();
        let window = Window::new(at("2026-03-19T00:00:00Z"), at("2026-03-21T00:00:00Z"));
        let expansion = calendar(&all)
            .occurrences(&window, |_| None)
            .strict()
            .unwrap();
        let ends: Vec<Timestamp> = expansion
            .occurrences()
            .iter()
            .map(super::Occurrence::ends)
            .collect();
        assert_eq!(ends, [at("2026-04-10T07:00:00Z")], "{lines:?}");
        assert!(!expansion.cut_short(), "{lines:?}");
    }
}

#[test]
fn an_event_to_the_end_of_the_calendar_does_not_cut_the_answer_short() {
    let event = [
        "BEGIN:VEVENT",
        "DTSTART;TZID=X:20260320T090000",
        "DTEND;TZID=X:99991201T000000",
        "END:VEVENT",
    ];
    let window = Window::new(at("2026-07-01T00:00:00Z"), at("2026-07-02T00:00:00Z"));
    let expansion = calendar(&[&AMSTERDAM[..], &event].concat())
        .occurrences(&window, |_| None)
        .strict()
        .unwrap();
    assert_eq!(expansion.occurrences().len(), 1);
    assert!(!expansion.cut_short());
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
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
    assert_eq!(expansion.occurrences().len(), 1);
    assert!(!expansion.cut_short());
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("9999-01-01T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
    assert!(expansion.cut_short());
    let counted = event(&["DTSTART:20260101T000000Z", "RRULE:FREQ=SECONDLY"]);
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2027-01-01T00:00:00Z"));
    let expansion = counted.occurrences(&window, database).strict().unwrap();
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
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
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
    let error = calendar
        .occurrences(&window, |_| None)
        .strict()
        .unwrap_err();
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
        .strict()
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
fn a_time_whose_length_ends_past_the_last_instant_is_none() {
    // Twenty-three hours from midnight on the 30th of December 9999 end
    // past the last instant, 22:00 that day, so that time is none: the one
    // time of an event that does not recur, and an `RDATE` of one that does,
    // whose start a day earlier ends in time.
    let window = Window::new(at("9999-12-29T00:00:00Z"), Timestamp::MAX);
    let single = event(&["DTSTART:99991230T000000", "DURATION:PT23H"]);
    let expansion = single.occurrences(&window, database).strict().unwrap();
    assert_eq!(expansion.occurrences(), []);
    assert!(!expansion.cut_short());
    let recurring = event(&[
        "DTSTART:99991229T000000",
        "RDATE:99991230T000000",
        "DURATION:PT23H",
    ]);
    let expansion = recurring.occurrences(&window, database).strict().unwrap();
    let times: Vec<(String, String)> = expansion
        .occurrences()
        .iter()
        .map(|occurrence| {
            (
                occurrence.starts().to_string(),
                occurrence.ends().to_string(),
            )
        })
        .collect();
    assert_eq!(
        times,
        [(
            "9999-12-29T00:00:00Z".to_owned(),
            "9999-12-29T23:00:00Z".to_owned()
        )]
    );
    assert!(!expansion.cut_short());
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
            .strict()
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
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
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
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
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

/// A calendar of `count` events, each `lines` with a `UID` and a `SUMMARY`
/// of its place, from 0.
fn events(count: usize, lines: &[&str]) -> Calendar {
    let mut all = Vec::new();
    for place in 0..count {
        all.push("BEGIN:VEVENT".to_owned());
        all.push(format!("UID:{place}"));
        all.push(format!("SUMMARY:{place}"));
        all.extend(lines.iter().map(|line| (*line).to_owned()));
        all.push("END:VEVENT".to_owned());
    }
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    calendar(&all)
}

#[test]
fn the_earliest_of_many_rules_are_answered_each_walked_no_further_than_the_latest_held() {
    let calendar = events(25, &["DTSTART:20260101T000000Z", "RRULE:FREQ=SECONDLY"]);
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2026-01-02T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
    // Each of the first 400 seconds, once for each event, in their order.
    assert_eq!(expansion.occurrences().len(), MOST_OCCURRENCES);
    assert!(expansion.cut_short());
    let last = expansion.occurrences().last().unwrap();
    assert_eq!(last.starts(), at("2026-01-01T00:06:39Z"));
    assert_eq!(last.event().summary(), Some("24"));
    // The rules name 250,000 times. Each walk after the first ends at the
    // latest of those held, so 47,778 are found, and no more than one past
    // the most answered are held at once.
    assert!(expansion.found < 50_000, "{}", expansion.found);
}

#[test]
fn a_time_past_the_most_in_a_later_event_still_cuts_the_answer_short() {
    // The first event fills the answer to its last; the second's time in
    // June is one more, which its walk must reach for the answer to say it
    // is cut short.
    let rule = format!("RRULE:FREQ=MINUTELY;COUNT={MOST_OCCURRENCES}");
    let calendar = calendar(&[
        "BEGIN:VEVENT",
        "UID:a",
        "DTSTART:20260101T000000Z",
        &rule,
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:b",
        "DTSTART:20250601T000000Z",
        "RRULE:FREQ=YEARLY",
        "END:VEVENT",
    ]);
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2027-01-01T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
    assert_eq!(expansion.occurrences().len(), MOST_OCCURRENCES);
    assert!(expansion.cut_short());
    let last = expansion.occurrences().last().unwrap();
    assert_eq!(last.starts(), at("2026-01-07T22:39:00Z"));
}

#[test]
fn the_rules_of_one_expansion_name_no_more_times_than_it_may_in_all() {
    // Twenty rules each name 10,000 times, the first half of each minute,
    // the same times: the 200,000 an expansion may name. The last rule's
    // times, the 30th second of each minute, are then not named.
    let first_half: Vec<String> = (0..30_u8).map(|second| second.to_string()).collect();
    let rule = format!("RRULE:FREQ=SECONDLY;BYSECOND={}", first_half.join(","));
    let mut lines = vec!["DTSTART:20260101T000000Z"];
    lines.extend([rule.as_str(); 20]);
    lines.push("RRULE:FREQ=MINUTELY;BYSECOND=30");
    let calendar = events(1, &lines);
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2026-01-02T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
    assert_eq!(expansion.occurrences().len(), MOST_OCCURRENCES);
    assert!(expansion.cut_short());
    let thirtieth = expansion
        .occurrences()
        .iter()
        .filter(|occurrence| occurrence.starts().as_second() % 60 == 30)
        .count();
    assert_eq!(thirtieth, 0);
    let last = expansion.occurrences().last().unwrap();
    assert_eq!(last.starts(), at("2026-01-01T05:33:09Z"));
}

#[test]
fn the_rules_of_one_expansion_take_no_more_steps_than_it_may_in_all() {
    // Each rule of every second lays out the 86,400 seconds of a day and
    // examines the one day: 54 of them are 4,665,654 steps, and the 55th
    // has not the 86,400 it needs left, so it names none.
    let calendar = events(55, &["DTSTART:20260101T000000Z", "RRULE:FREQ=SECONDLY"]);
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2026-01-01T00:00:10Z"));
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
    assert!(expansion.cut_short());
    assert_eq!(expansion.occurrences().len(), 54 * 10 + 1);
    let of_last: Vec<String> = expansion
        .occurrences()
        .iter()
        .filter(|occurrence| occurrence.event().summary() == Some("54"))
        .map(|occurrence| occurrence.starts().to_string())
        .collect();
    assert_eq!(of_last, ["2026-01-01T00:00:00Z"]);
    let last = expansion.occurrences().last().unwrap();
    assert_eq!(last.starts(), at("2026-01-01T00:00:09Z"));
    assert_eq!(last.event().summary(), Some("53"));
}

#[test]
fn exceptions_and_overrides_are_found_in_any_order_they_are_written() {
    // The EXDATEs are out of order and one is given twice, and two
    // overrides of this and the future replace the same time: the later
    // in the file moves the times after it.
    let calendar = calendar(&[
        "BEGIN:VEVENT",
        "UID:a",
        "DTSTART:20260101T090000Z",
        "RRULE:FREQ=DAILY;COUNT=8",
        "EXDATE:20260105T090000Z,20260102T090000Z",
        "EXDATE:20260102T090000Z",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:a",
        "RECURRENCE-ID:20260104T090000Z",
        "DTSTART:20260104T100000Z",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:a",
        "RECURRENCE-ID;RANGE=THISANDFUTURE:20260106T090000Z",
        "DTSTART:20260106T110000Z",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:a",
        "RECURRENCE-ID;RANGE=THISANDFUTURE:20260106T090000Z",
        "DTSTART:20260106T120000Z",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:a",
        "RECURRENCE-ID:20260103T090000Z",
        "DTSTART:20260103T080000Z",
        "END:VEVENT",
    ]);
    assert_eq!(
        starts(&calendar, "2026-01-01T00:00:00Z", "2026-02-01T00:00:00Z"),
        [
            "2026-01-01T09:00:00Z",
            "2026-01-03T08:00:00Z",
            "2026-01-04T10:00:00Z",
            "2026-01-06T11:00:00Z",
            "2026-01-06T12:00:00Z",
            "2026-01-07T12:00:00Z",
            "2026-01-08T12:00:00Z"
        ]
    );
}

#[test]
fn an_rdate_is_a_time_named_from_what_the_expansion_may_name() {
    // The first event's twenty rules name the 200,000 times an expansion
    // may; the second's `RDATE` is one more, and is not named.
    let first_half: Vec<String> = (0..30_u8).map(|second| second.to_string()).collect();
    let rule = format!("RRULE:FREQ=SECONDLY;BYSECOND={}", first_half.join(","));
    let mut lines = vec![
        "BEGIN:VEVENT",
        "UID:a",
        "SUMMARY:a",
        "DTSTART:20260101T000000Z",
    ];
    lines.extend([rule.as_str(); 20]);
    lines.extend([
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:r",
        "SUMMARY:r",
        "DTSTART:20260101T000000Z",
        "RDATE:20260101T000030Z",
        "END:VEVENT",
    ]);
    let calendar = calendar(&lines);
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2026-01-02T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database).strict().unwrap();
    assert!(expansion.cut_short());
    let of_r: Vec<String> = expansion
        .occurrences()
        .iter()
        .filter(|occurrence| occurrence.event().summary() == Some("r"))
        .map(|occurrence| occurrence.starts().to_string())
        .collect();
    assert_eq!(of_r, ["2026-01-01T00:00:00Z"]);
}

#[test]
fn past_the_times_an_expansion_may_name_an_rdate_cuts_it_short() {
    // The `RDATE`s alone name times: as many as an expansion may are
    // named, and one more cuts the answer short. All are the start, so the
    // answer is that one time either way.
    let named = |rdates: usize| {
        let all = vec!["20260101T000000Z"; rdates];
        let mut lines = vec!["DTSTART:20260101T000000Z".to_owned()];
        lines.extend(
            all.chunks(10_000)
                .map(|line| format!("RDATE:{}", line.join(","))),
        );
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let window = Window::new(at("2026-01-01T00:00:00Z"), at("2026-01-02T00:00:00Z"));
        let expansion = event(&lines)
            .occurrences(&window, database)
            .strict()
            .unwrap();
        (expansion.occurrences().len(), expansion.cut_short())
    };
    assert_eq!(named(200_000), (1, false));
    assert_eq!(named(200_001), (1, true));
}

#[test]
fn each_exdate_is_a_step_and_past_the_last_none_of_its_recurrence_is_answered() {
    // 54 rules of every second leave 9,450 of the steps an expansion may
    // take: as many `EXDATE`s are taken, and one more is past them.
    let answered = |exdates: usize| {
        let mut lines = Vec::new();
        for place in 0..54 {
            lines.extend([
                "BEGIN:VEVENT".to_owned(),
                format!("UID:{place}"),
                "DTSTART:20260101T000000Z".to_owned(),
                "RRULE:FREQ=SECONDLY".to_owned(),
                "END:VEVENT".to_owned(),
            ]);
        }
        lines.extend([
            "BEGIN:VEVENT".to_owned(),
            "UID:x".to_owned(),
            "SUMMARY:x".to_owned(),
            "DTSTART:20260101T000005Z".to_owned(),
            "RDATE:20260101T000006Z".to_owned(),
            format!("EXDATE:{}", vec!["20250101T000000Z"; exdates].join(",")),
            "END:VEVENT".to_owned(),
        ]);
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let window = Window::new(at("2026-01-01T00:00:00Z"), at("2026-01-01T00:00:10Z"));
        let expansion = calendar(&lines)
            .occurrences(&window, database)
            .strict()
            .unwrap();
        let of_x = expansion
            .occurrences()
            .iter()
            .filter(|occurrence| occurrence.event().summary() == Some("x"))
            .count();
        (of_x, expansion.cut_short())
    };
    assert_eq!(answered(9_450), (2, false));
    assert_eq!(answered(9_451), (0, true));
}

#[test]
fn the_overrides_of_a_uid_are_found_once_however_many_events_share_it() {
    let mut lines = Vec::new();
    for summary in ["m", "o"] {
        for _ in 0..200 {
            lines.extend(["BEGIN:VEVENT", "UID:a", "DTSTAMP:20260101T000000Z"]);
            lines.push(if summary == "m" {
                "SUMMARY:m"
            } else {
                "SUMMARY:o"
            });
            if summary == "o" {
                lines.push("RECURRENCE-ID:20260101T000000Z");
                lines.push("DTSTART:20260101T010000Z");
            } else {
                lines.push("DTSTART:20260101T000000Z");
            }
            lines.push("END:VEVENT");
        }
    }
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2026-01-02T00:00:00Z"));
    let expansion = calendar(&lines)
        .occurrences(&window, database)
        .strict()
        .unwrap();
    // Each event once, the overrides with the first of their `UID` alone,
    // where 200 for each event would be 40,200.
    assert_eq!(expansion.found, 400);
    assert_eq!(expansion.occurrences().len(), 400);
    assert!(!expansion.cut_short());
}

#[test]
fn an_event_with_no_uid_is_overridden_by_nothing_and_overrides_nothing() {
    let calendar = calendar(&[
        "BEGIN:VEVENT",
        "DTSTAMP:20260101T000000Z",
        "SUMMARY:m",
        "DTSTART:20260101T090000Z",
        "RRULE:FREQ=DAILY;COUNT=2",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "DTSTAMP:20260101T000000Z",
        "SUMMARY:o",
        "RECURRENCE-ID:20260102T090000Z",
        "DTSTART:20260102T120000Z",
        "END:VEVENT",
    ]);
    let found = starts(&calendar, "2026-01-01T00:00:00Z", "2026-01-03T00:00:00Z");
    assert_eq!(
        found,
        [
            "2026-01-01T09:00:00Z",
            "2026-01-02T09:00:00Z",
            "2026-01-02T12:00:00Z"
        ]
    );
}

/// A calendar of the events `events`, each its lines.
fn of(events: &[&[&str]]) -> Calendar {
    let mut lines = vec!["BEGIN:VCALENDAR"];
    for event in events {
        lines.push("BEGIN:VEVENT");
        lines.extend(*event);
        lines.push("END:VEVENT");
    }
    lines.push("END:VCALENDAR");
    Calendar::read(lines.join("\r\n").as_bytes(), Limits::new()).unwrap()
}

/// What is answered of `calendar` on two days: when each time starts, and
/// the kind and the line of each event passed over.
fn answered(calendar: &Calendar) -> (Vec<String>, Vec<(&'static str, Option<usize>)>) {
    let window = Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-26T00:00:00Z"));
    let expansion = calendar.occurrences(&window, database);
    assert!(!expansion.cut_short());
    let starts = expansion.occurrences().iter();
    let unread = expansion.unread().iter();
    (
        starts.map(|each| each.starts().to_string()).collect(),
        unread.map(|error| (error.kind(), error.line())).collect(),
    )
}

#[test]
fn an_event_that_cannot_be_read_hides_no_other() {
    let nine: &[&str] = &["UID:9", "DTSTART:20261224T090000Z"];
    let noon: &[&str] = &["UID:12", "DTSTART:20261224T120000Z"];
    let both = ["2026-12-24T09:00:00Z", "2026-12-24T12:00:00Z"].map(str::to_owned);
    for (lines, kind, line) in [
        (&["DTSTART:tomorrow"][..], "value", 1),
        (&["DTSTART;TZID=Nowhere:20261224T100000"], "zone", 1),
        (
            &[
                "DTSTART:20261224T100000Z",
                "DTEND;TZID=Nowhere:20261224T110000",
            ],
            "zone",
            2,
        ),
        (
            &[
                "DTSTART:20261224T100000Z",
                "RDATE;VALUE=PERIOD;TZID=Nowhere:20261225T100000/PT1H",
            ],
            "zone",
            2,
        ),
        (
            &[
                "DTSTART:20261224T100000Z",
                "RRULE:FREQ=DAILY;COUNT=2",
                "EXDATE;TZID=Nowhere:20261225T100000",
            ],
            "zone",
            3,
        ),
    ] {
        for (events, before) in [
            ([lines, nine, noon], 0),
            ([nine, lines, noon], 4),
            ([nine, noon, lines], 8),
        ] {
            let calendar = of(&events);
            let (starts, unread) = answered(&calendar);
            assert_eq!(starts, both, "{lines:?}");
            assert_eq!(unread, [(kind, Some(2 + before + line))], "{lines:?}");
            let window = Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-26T00:00:00Z"));
            let strict = calendar.occurrences(&window, database).strict();
            assert_eq!(strict.unwrap_err().kind(), kind);
        }
    }
    let calendar = of(&[nine, noon]);
    assert_eq!(answered(&calendar), (both.to_vec(), vec![]));
}

#[test]
fn each_event_passed_over_is_told_in_the_order_of_the_file() {
    // The first is found out once every event is read, and the second as it is.
    let calendar = of(&[
        &["DTSTART;TZID=Nowhere:20261224T100000"],
        &["DTSTART:tomorrow"],
        &["DTSTART;TZID=Nowhere:20261224T110000"],
    ]);
    let unread = vec![("zone", Some(3)), ("value", Some(6)), ("zone", Some(9))];
    assert_eq!(answered(&calendar), (vec![], unread));
    // One that happens at no time names no zone it is read in.
    let calendar = of(&[&["UID:1", "EXDATE;TZID=Nowhere:20261224T100000"]]);
    assert_eq!(answered(&calendar), (vec![], vec![]));
}

#[test]
fn an_event_and_its_override_are_passed_over_apart() {
    let master: &[&str] = &[
        "UID:1",
        "DTSTART:20261224T090000Z",
        "RRULE:FREQ=DAILY;COUNT=2",
    ];
    let moved: &[&str] = &[
        "UID:1",
        "RECURRENCE-ID:20261225T090000Z",
        "DTSTART:20261225T150000Z",
    ];
    let as_it_was = ["2026-12-24T09:00:00Z", "2026-12-25T09:00:00Z"].map(str::to_owned);
    for range in ["RECURRENCE-ID", "RECURRENCE-ID;RANGE=THISANDFUTURE"] {
        let id = format!("{range}:20261225T090000Z");
        let lost = ["UID:1", &id, "DTSTART;TZID=Nowhere:20261225T150000"];
        let (starts, unread) = answered(&of(&[&lost, master]));
        assert_eq!(starts, as_it_was, "the time it replaces is its event's");
        assert_eq!(unread, [("zone", Some(5))]);
    }
    let lost: &[&str] = &["UID:1", "DTSTART;TZID=Nowhere:20261224T090000"];
    let (starts, unread) = answered(&of(&[moved, lost]));
    assert_eq!(starts, ["2026-12-25T15:00:00Z"], "it stands on its own");
    assert_eq!(unread, [("zone", Some(9))]);
}

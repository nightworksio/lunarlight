use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::*;
use crate::{Calendar, Limits};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn period(kind: BusyType, from: &str, until: &str) -> BusyPeriod {
    BusyPeriod::new(kind, at(from), at(until))
}

/// The calendar of the events `events` holds, each its lines.
fn calendar(events: &[&[&str]]) -> Calendar {
    let mut text = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//T//T//EN\r\n");
    for (uid, lines) in events.iter().enumerate() {
        text.push_str("BEGIN:VEVENT\r\nUID:");
        text.push_str(&uid.to_string());
        text.push_str("\r\n");
        for line in *lines {
            text.push_str(line);
            text.push_str("\r\n");
        }
        text.push_str("END:VEVENT\r\n");
    }
    text.push_str("END:VCALENDAR\r\n");
    Calendar::read(text.as_bytes(), Limits::new()).unwrap()
}

/// The busy times of `calendar` on the 24th of December 2026, in UTC.
fn on_the_24th(calendar: &Calendar) -> Busy {
    calendar.busy(
        &Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-25T00:00:00Z")),
        |name| TimeZone::get(name).ok(),
    )
}

#[test]
fn a_type_is_read_in_any_case_and_one_it_does_not_know_is_busy() {
    for kind in BusyType::ALL {
        assert_eq!(BusyType::from_word(&kind.word().to_lowercase()), kind);
    }
    assert_eq!(BusyType::from_word("X-OUT-OF-OFFICE"), BusyType::Busy);
    let words: Vec<&str> = BusyType::ALL.iter().map(|kind| kind.word()).collect();
    assert_eq!(
        words,
        ["FREE", "BUSY", "BUSY-UNAVAILABLE", "BUSY-TENTATIVE"]
    );
    let ranks: Vec<u8> = BusyType::ALL.iter().map(|kind| kind.rank()).collect();
    assert_eq!(ranks, [0, 1, 2, 3]);
}

#[test]
fn a_period_says_what_it_is_and_when() {
    let busy = period(
        BusyType::BusyTentative,
        "2026-12-24T09:00:00Z",
        "2026-12-24T10:00:00Z",
    );
    assert_eq!(busy.kind(), BusyType::BusyTentative);
    assert_eq!(busy.from(), at("2026-12-24T09:00:00Z"));
    assert_eq!(busy.until(), at("2026-12-24T10:00:00Z"));
}

#[test]
fn periods_of_one_type_that_overlap_or_touch_become_one() {
    use BusyType::{Busy, BusyTentative, Free};
    let merged = merged(vec![
        period(Busy, "2026-12-24T13:00:00Z", "2026-12-24T14:00:00Z"),
        period(Busy, "2026-12-24T11:00:00Z", "2026-12-24T12:00:00Z"),
        period(Busy, "2026-12-24T12:00:00Z", "2026-12-24T12:30:00Z"),
        period(Busy, "2026-12-24T11:15:00Z", "2026-12-24T11:45:00Z"),
        period(Busy, "2026-12-24T15:00:00Z", "2026-12-24T15:00:00Z"),
        period(Busy, "2026-12-24T16:00:00Z", "2026-12-24T15:00:00Z"),
        period(
            BusyTentative,
            "2026-12-24T11:00:00Z",
            "2026-12-24T11:30:00Z",
        ),
        period(Free, "2026-12-24T11:00:00Z", "2026-12-24T11:30:00Z"),
    ]);
    assert_eq!(
        merged,
        [
            period(Free, "2026-12-24T11:00:00Z", "2026-12-24T11:30:00Z"),
            period(Busy, "2026-12-24T11:00:00Z", "2026-12-24T12:30:00Z"),
            period(
                BusyTentative,
                "2026-12-24T11:00:00Z",
                "2026-12-24T11:30:00Z"
            ),
            period(Busy, "2026-12-24T13:00:00Z", "2026-12-24T14:00:00Z"),
        ]
    );
}

#[test]
fn an_event_takes_its_time_unless_it_is_transparent_or_cancelled() {
    let calendar = calendar(&[
        &["DTSTART:20261224T090000Z", "DTEND:20261224T100000Z"],
        &[
            "DTSTART:20261224T100000Z",
            "DTEND:20261224T110000Z",
            "STATUS:CONFIRMED",
            "TRANSP:OPAQUE",
        ],
        &[
            "DTSTART:20261224T120000Z",
            "DTEND:20261224T130000Z",
            "STATUS:TENTATIVE",
        ],
        &[
            "DTSTART:20261224T140000Z",
            "DTEND:20261224T150000Z",
            "TRANSP:TRANSPARENT",
        ],
        &[
            "DTSTART:20261224T160000Z",
            "DTEND:20261224T170000Z",
            "STATUS:CANCELLED",
        ],
    ]);
    let busy = on_the_24th(&calendar);
    assert_eq!(
        busy.periods().unwrap(),
        [
            period(
                BusyType::Busy,
                "2026-12-24T09:00:00Z",
                "2026-12-24T11:00:00Z"
            ),
            period(
                BusyType::BusyTentative,
                "2026-12-24T12:00:00Z",
                "2026-12-24T13:00:00Z"
            ),
        ]
    );
    assert!(!busy.cut_short());
}

#[test]
fn a_time_is_cut_to_the_window_and_one_that_takes_none_is_left_out() {
    let calendar = calendar(&[
        &["DTSTART:20261223T200000Z", "DTEND:20261224T020000Z"],
        &["DTSTART:20261224T230000Z", "DTEND:20261225T020000Z"],
        &["DTSTART:20261224T120000Z"],
    ]);
    assert_eq!(
        on_the_24th(&calendar).periods().unwrap(),
        [
            period(
                BusyType::Busy,
                "2026-12-24T00:00:00Z",
                "2026-12-24T02:00:00Z"
            ),
            period(
                BusyType::Busy,
                "2026-12-24T23:00:00Z",
                "2026-12-25T00:00:00Z"
            ),
        ]
    );
}

#[test]
fn an_expansion_cut_short_says_so() {
    let calendar = calendar(&[&[
        "DTSTART:20260101T000000Z",
        "DURATION:PT1M",
        "RRULE:FREQ=MINUTELY",
    ]]);
    let busy = calendar.busy(
        &Window::new(at("2026-01-01T00:00:00Z"), at("2027-01-01T00:00:00Z")),
        |_| None,
    );
    assert!(busy.cut_short());
    assert_eq!(
        busy.at_least(),
        [period(
            BusyType::Busy,
            "2026-01-01T00:00:00Z",
            "2026-01-07T22:40:00Z"
        )]
    );
    // What is missing is not called free.
    let error = busy.periods().unwrap_err();
    assert_eq!((error.kind(), error.line()), ("cut_short", None));
    assert_eq!(
        error.to_string(),
        "the calendar has more times than are worked out"
    );
    assert_eq!(Busy::default().periods().unwrap(), []);
}

#[test]
fn a_time_nobody_knows_is_never_called_free() {
    let calendar = calendar(&[&["DTSTART;TZID=Nowhere:20261224T090000"]]);
    let error = calendar
        .busy(
            &Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-25T00:00:00Z")),
            |_| None,
        )
        .periods()
        .unwrap_err();
    assert_eq!((error.kind(), error.line()), ("zone", Some(6)));
    let some = calendar_of_two();
    let busy = on_the_24th(&some);
    let nine = period(
        BusyType::Busy,
        "2026-12-24T09:00:00Z",
        "2026-12-24T10:00:00Z",
    );
    assert_eq!(busy.at_least(), [nine]);
    assert!(!busy.cut_short());
    let unread: Vec<_> = busy.unread().iter().map(Error::kind).collect();
    assert_eq!(unread, ["value"]);
    assert_eq!(busy.periods().unwrap_err(), busy.unread()[0]);
}

/// An hour on the 24th, and an event whose start is no time.
fn calendar_of_two() -> Calendar {
    calendar(&[
        &["DTSTART:20261224T090000Z", "DTEND:20261224T100000Z"],
        &["DTSTART:tomorrow"],
    ])
}

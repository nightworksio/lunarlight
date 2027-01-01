use jiff::civil::{date, datetime};

use super::*;
use crate::{Calendar, Limits};

/// The events `lines` hold, written as one calendar.
fn events(lines: &str) -> Result<Vec<Event>, Error> {
    let text = format!("BEGIN:VCALENDAR\r\n{lines}\r\nEND:VCALENDAR\r\n");
    Calendar::read(text.as_bytes(), Limits::new())?
        .events()
        .strict()
}

#[test]
fn an_event_is_read_into_its_parts() {
    let events = events(concat!(
        "BEGIN:VEVENT\r\n",
        "UID:a@example.com\r\nSEQUENCE:2\r\nDTSTAMP:20261203T100000Z\r\n",
        "DTSTART;TZID=Europe/Amsterdam:20261224T090000\r\nDTEND;TZID=Europe/Amsterdam:20261224T100000\r\n",
        "SUMMARY:Kerst\\; borrel\r\nDESCRIPTION:Regel 1\\nRegel 2\r\nLOCATION:Zaal\\, boven\r\n",
        "URL:https://example.com/x\r\nSTATUS:confirmed\r\nTRANSP:TRANSPARENT\r\nX-OTHER:1\r\n",
        "BEGIN:X-NOTE\r\nEND:X-NOTE\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT5M\r\n",
        "END:VALARM\r\nEND:VEVENT",
    ))
    .unwrap();
    let event = &events[0];
    assert_eq!(event.uid(), Some("a@example.com"));
    assert_eq!(event.sequence(), Some(2));
    assert_eq!(event.stamp(), Some("2026-12-03T10:00:00Z".parse().unwrap()));
    assert_eq!(
        event.start(),
        Some(&When::Zoned {
            wall: datetime(2026, 12, 24, 9, 0, 0, 0),
            zone: "Europe/Amsterdam".to_owned()
        })
    );
    assert!(matches!(event.end(), Some(When::Zoned { .. })));
    assert_eq!(event.duration(), None);
    assert_eq!(event.summary(), Some("Kerst; borrel"));
    assert_eq!(event.description(), Some("Regel 1\nRegel 2"));
    assert_eq!(event.location(), Some("Zaal, boven"));
    assert_eq!(event.url(), Some("https://example.com/x"));
    assert_eq!(event.status(), Some(Status::Confirmed));
    assert_eq!(event.transparency(), Some(Transparency::Transparent));
    assert_eq!(event.extra().len(), 1);
    assert_eq!(event.extra()[0].name(), "X-OTHER");
    assert_eq!(event.components().len(), 1);
    assert_eq!(event.components()[0].name(), "X-NOTE");
    assert_eq!(event.alarms().len(), 1);
    assert_eq!(event.alarms()[0].line(), Some(17));
    assert_eq!(event.line(), Some(2));
}

#[test]
fn a_typed_property_that_cannot_be_read_is_kept_as_written() {
    let events = events(concat!(
        "BEGIN:VEVENT\r\nSTATUS:MAYBE\r\nTRANSP:OPEN\r\nSEQUENCE:-1\r\nDTSTAMP:20261203T100000\r\n",
        "SUMMARY:a\r\nSUMMARY:b\r\nEND:VEVENT",
    ))
    .unwrap();
    let event = &events[0];
    assert_eq!(event.status(), None);
    assert_eq!(event.transparency(), None);
    assert_eq!(event.sequence(), None);
    assert_eq!(event.stamp(), None);
    assert_eq!(event.summary(), Some("a"));
    let kept: Vec<&str> = event.extra().iter().map(Property::name).collect();
    assert_eq!(kept, ["STATUS", "TRANSP", "SEQUENCE", "DTSTAMP", "SUMMARY"]);
}

#[test]
fn a_time_an_event_is_placed_by_is_refused_where_it_cannot_be_read() {
    for (lines, kind, line) in [
        ("DTSTART:20260230", "value", 3),
        ("DTSTART:20261224\r\nDTSTART:20261225", "value", 4),
        ("DTEND:x", "value", 3),
        ("DTEND:20261224\r\nDTEND:20261225", "value", 4),
        ("DURATION:1H", "value", 3),
        ("DURATION:PT1H\r\nDURATION:PT1H", "value", 4),
        ("DURATION:PT1H\r\nDTEND:20261225", "end_and_duration", 4),
        (
            "DTEND:20261225\r\nX:1\r\nDURATION:PT1H",
            "end_and_duration",
            5,
        ),
    ] {
        let error = events(&format!("BEGIN:VEVENT\r\n{lines}\r\nEND:VEVENT")).unwrap_err();
        assert_eq!((error.kind(), error.line()), (kind, Some(line)), "{lines}");
    }
}

#[test]
fn an_event_that_ends_by_both_is_refused_without_a_line_where_it_was_made() {
    let component = Component::new("VEVENT")
        .with_property(Property::raw("DTEND", "20261224"))
        .with_property(Property::raw("DURATION", "PT1H"));
    let error = Event::read(&component).unwrap_err();
    assert_eq!((error.kind(), error.line()), ("end_and_duration", None));
}

#[test]
fn an_event_is_written_in_one_order_its_typed_parts_first() {
    let stamp = "2026-12-03T10:00:00Z".parse().unwrap();
    let event = Event::new("a@example.com", stamp)
        .with_sequence(1)
        .with_start(When::Utc("2026-12-24T09:00:00Z".parse().unwrap()))
        .with_duration(Duration::parse("PT1H").unwrap())
        .with_end(When::Utc("2026-12-24T10:00:00Z".parse().unwrap()))
        .with_summary("t")
        .with_description("")
        .with_location("l")
        .with_url("https://example.com")
        .with_status(Status::Cancelled)
        .with_transparency(Transparency::Opaque)
        .with_property(Property::raw("X-A", "1"))
        .with_component(Component::new("X-NOTE"))
        .with_alarm(Alarm::new(
            crate::Action::Display,
            crate::Trigger::At(Timestamp::UNIX_EPOCH),
        ));
    let component = event.to_component().unwrap();
    let names: Vec<&str> = component.properties().iter().map(Property::name).collect();
    assert_eq!(
        names,
        [
            "UID",
            "SEQUENCE",
            "DTSTAMP",
            "DTSTART",
            "DTEND",
            "SUMMARY",
            "DESCRIPTION",
            "LOCATION",
            "URL",
            "STATUS",
            "TRANSP",
            "X-A"
        ]
    );
    assert_eq!(component.find("DESCRIPTION").unwrap().value(), "");
    assert_eq!(component.find("STATUS").unwrap().value(), "CANCELLED");
    let held: Vec<&str> = component.components().iter().map(Component::name).collect();
    assert_eq!(held, ["VALARM", "X-NOTE"]);
    let ended = Event::new("u", stamp)
        .with_end(When::Date(date(2026, 1, 2)))
        .with_duration(Duration::parse("P1D").unwrap());
    let names: Vec<String> = ended
        .to_component()
        .unwrap()
        .properties()
        .iter()
        .map(|property| property.name().to_owned())
        .collect();
    assert_eq!(names, ["UID", "DTSTAMP", "DURATION"]);
}

#[test]
fn an_absent_part_is_left_out() {
    let component = Event::default().to_component().unwrap();
    assert_eq!(component.properties(), []);
}

#[test]
fn a_time_past_four_digits_of_years_is_refused_when_written() {
    let stamp = "2026-12-03T10:00:00Z".parse().unwrap();
    for event in [
        Event::new("u", Timestamp::MIN),
        Event::new("u", stamp).with_start(When::Date(date(-1, 1, 1))),
        Event::new("u", stamp).with_end(When::Date(date(-1, 1, 1))),
        Event::new("u", stamp).with_alarm(Alarm::new(
            crate::Action::Audio,
            crate::Trigger::At(Timestamp::MIN),
        )),
    ] {
        assert_eq!(event.to_component().unwrap_err().kind(), "year");
    }
}

#[test]
fn each_word_is_read_in_any_case() {
    for status in Status::ALL {
        assert_eq!(
            worded(&Status::ALL, Status::word, &status.word().to_lowercase()),
            Some(status)
        );
    }
    for transparency in Transparency::ALL {
        assert_eq!(
            worded(&Transparency::ALL, Transparency::word, transparency.word()),
            Some(transparency)
        );
    }
}

#[test]
fn nothing_an_event_says_is_shown() {
    let event = Event::new("secret-uid", Timestamp::UNIX_EPOCH).with_summary("password hunter2");
    assert_eq!(
        format!("{event:?}"),
        "Event { start: false, end: false, duration: false, rules: 0, rdates: 0, exdates: 0, recurrence_id: false, extra: 0, alarms: 0, components: 0, line: None, .. }"
    );
}

#[test]
fn the_times_an_event_recurs_by_are_typed_and_written_back() {
    use crate::{Duration, Period, Range, Rdate, Rule};
    let at = |text: &str| When::Utc(text.parse().unwrap());
    let stamp = "2026-01-01T00:00:00Z".parse().unwrap();
    let event = Event::new("r@example.com", stamp)
        .with_start(at("2026-01-05T09:00:00Z"))
        .with_rule(Rule::parse("FREQ=WEEKLY;COUNT=3").unwrap())
        .with_rdate(Rdate::At(at("2026-01-07T09:00:00Z")))
        .with_rdate(Rdate::During(Period::lasting(
            at("2026-01-08T09:00:00Z"),
            Duration::new(false, 0, 900),
        )))
        .with_exdate(at("2026-01-12T09:00:00Z"))
        .with_recurrence_id(at("2026-01-05T09:00:00Z"), Range::ThisAndFuture);
    let component = event.to_component().unwrap();
    let read = Event::read(&component).unwrap();
    assert_eq!(read.rules(), event.rules());
    assert_eq!(read.rdates(), event.rdates());
    assert_eq!(read.exdates(), event.exdates());
    assert_eq!(
        read.recurrence_id(),
        Some((&at("2026-01-05T09:00:00Z"), Range::ThisAndFuture))
    );
    assert_eq!(read.rdates()[1].start(), &at("2026-01-08T09:00:00Z"));
    let far = Event::new("f", stamp)
        .with_start(at("2026-01-05T09:00:00Z"))
        .with_rdate(Rdate::During(Period::ending(
            at("2026-01-08T09:00:00Z"),
            When::Date(jiff::civil::date(10_000 - 1, 1, 1)),
        )));
    assert!(far.to_component().is_ok());
}

#[test]
fn an_alarm_that_cannot_be_read_refuses_its_event_after_the_event_s_own_times() {
    let alarm = "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:x\r\nEND:VALARM";
    let error = events(&format!("BEGIN:VEVENT\r\n{alarm}\r\nEND:VEVENT")).unwrap_err();
    assert_eq!((error.kind(), error.line()), ("value", Some(5)));
    let error = events(&format!(
        "BEGIN:VEVENT\r\n{alarm}\r\nDTSTART:x\r\nEND:VEVENT"
    ))
    .unwrap_err();
    assert_eq!((error.kind(), error.line()), ("value", Some(7)));
}

#[test]
fn a_recurrence_id_of_another_kind_than_the_start_is_refused_on_its_line() {
    let error = events(
        "BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261224\r\nRECURRENCE-ID:20261224T090000Z\r\nEND:VEVENT",
    )
    .unwrap_err();
    assert_eq!((error.kind(), error.line()), ("value", Some(4)));
}

#[test]
fn what_its_reader_refuses_of_a_recurrence_is_refused_when_written() {
    use crate::{Duration, Period, Range, Rdate, Rule};
    let stamp = "2026-01-01T00:00:00Z".parse().unwrap();
    let day = When::Date(date(2026, 1, 5));
    let time = When::Floating(datetime(2026, 1, 5, 9, 0, 0, 0));
    let event = || Event::new("u", stamp);
    let rule = |text: &str| Rule::parse(text).unwrap();
    let refused = [
        event().with_rule(rule("FREQ=DAILY")),
        event()
            .with_start(day.clone())
            .with_rule(rule("FREQ=HOURLY")),
        event()
            .with_start(day.clone())
            .with_rule(rule("FREQ=DAILY;BYHOUR=9")),
        event()
            .with_start(day.clone())
            .with_rule(rule("FREQ=DAILY;BYMINUTE=9")),
        event()
            .with_start(day.clone())
            .with_rule(rule("FREQ=DAILY;BYSECOND=9")),
        event()
            .with_start(day.clone())
            .with_rdate(Rdate::At(time.clone())),
        event()
            .with_start(time.clone())
            .with_rdate(Rdate::At(day.clone())),
        event()
            .with_start(day.clone())
            .with_rdate(Rdate::During(Period::lasting(
                time.clone(),
                Duration::new(false, 0, 60),
            ))),
        event().with_rdate(Rdate::During(Period::lasting(
            time.clone(),
            Duration::new(false, 0, 60),
        ))),
        event().with_start(day.clone()).with_exdate(time.clone()),
        event().with_start(time.clone()).with_exdate(day.clone()),
        event()
            .with_start(day.clone())
            .with_recurrence_id(time.clone(), Range::This),
        event()
            .with_start(time.clone())
            .with_recurrence_id(day.clone(), Range::This),
        event()
            .with_start(When::Date(date(-1, 1, 1)))
            .with_rule(rule("FREQ=HOURLY")),
    ];
    for event in refused {
        let error = event.to_component().unwrap_err();
        assert_eq!(
            (error.kind(), error.line()),
            ("recurrence", None),
            "{event:?}"
        );
    }
    let fits = [
        event()
            .with_start(day.clone())
            .with_rule(rule("FREQ=DAILY"))
            .with_rdate(Rdate::At(day.clone()))
            .with_exdate(day.clone())
            .with_recurrence_id(day.clone(), Range::This),
        event()
            .with_start(time.clone())
            .with_rule(rule("FREQ=HOURLY;BYHOUR=9;BYMINUTE=0;BYSECOND=0"))
            .with_rdate(Rdate::At(time.clone()))
            .with_rdate(Rdate::During(Period::lasting(
                time.clone(),
                Duration::new(false, 0, 60),
            )))
            .with_exdate(time.clone())
            .with_recurrence_id(time.clone(), Range::This),
        event()
            .with_rdate(Rdate::At(day.clone()))
            .with_exdate(time.clone()),
    ];
    for event in fits {
        let component = event.to_component().unwrap();
        assert_eq!(Event::read(&component).unwrap(), event, "{event:?}");
    }
}

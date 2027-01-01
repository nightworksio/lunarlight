use jiff::Timestamp;
use jiff::tz::TimeZone;

use lunarlight_lines::Place;

use super::*;
use crate::{Calendar, Limits};

/// A place on line `line`, its byte made up.
fn on(line: usize) -> Place {
    Place::at(line.saturating_mul(10), line)
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn length(text: &str) -> Duration {
    Duration::parse(text).unwrap()
}

/// The calendar `lines` hold.
fn calendar(lines: &[&str]) -> Calendar {
    let text = [&["BEGIN:VCALENDAR"], lines, &["END:VCALENDAR", ""]]
        .concat()
        .join("\r\n");
    Calendar::read(text.as_bytes(), Limits::new()).unwrap()
}

/// A calendar of one event starting at `start` in UTC with the alarm
/// whose properties are `lines`.
fn alarmed(start: &str, lines: &[&str]) -> Calendar {
    let mut all = vec!["BEGIN:VEVENT", "UID:a", start, "BEGIN:VALARM"];
    all.extend_from_slice(lines);
    all.extend(["END:VALARM", "END:VEVENT"]);
    calendar(&all)
}

/// The alarm `lines` hold, or why it is refused, on which line.
fn read(lines: &[&str]) -> Result<Alarm, (&'static str, Option<usize>)> {
    let mut component = Component::new(ALARM);
    for line in lines {
        let (name, value) = line.split_once(':').unwrap();
        let mut parts = name.split(';');
        let mut property = Property::raw(parts.next().unwrap(), value);
        for param in parts {
            let (key, value) = param.split_once('=').unwrap();
            property = property.with_param(key, [value]);
        }
        component = component.with_property(property);
    }
    Alarm::read(&component).map_err(|error| (error.kind(), error.line()))
}

/// The instants `calendar`'s alarms fire at from `from` up to `until`.
fn fired_at(calendar: &Calendar, from: &str, until: &str) -> (Vec<String>, bool) {
    let alarms = calendar
        .alarms(&Window::new(at(from), at(until)), |name| {
            TimeZone::get(name).ok()
        })
        .strict()
        .unwrap();
    let fired = alarms
        .fired()
        .iter()
        .map(|firing| firing.at().to_string())
        .collect();
    (fired, alarms.cut_short())
}

#[test]
fn an_action_is_read_in_any_case_and_another_word_kept_in_upper_case() {
    for (word, action) in [
        ("audio", Action::Audio),
        ("Display", Action::Display),
        ("EMAIL", Action::Email),
        ("x-sms", Action::Other("X-SMS".to_owned())),
    ] {
        assert_eq!(Action::from_word(word), action);
        assert_eq!(action.word(), word.to_ascii_uppercase());
    }
    let shown: Vec<String> = [
        Action::Audio,
        Action::Display,
        Action::Email,
        Action::Other("SECRET".to_owned()),
    ]
    .iter()
    .map(|action| format!("{action:?}"))
    .collect();
    assert_eq!(shown, ["Audio", "Display", "Email", "Other(..)"]);
}

#[test]
fn a_trigger_is_a_length_from_either_end_or_a_moment_in_utc() {
    let relative = |offset: &str, related| Trigger::Relative {
        offset: length(offset),
        related,
    };
    for (lines, trigger) in [
        (vec!["TRIGGER:-PT15M"], relative("-PT15M", Related::Start)),
        (
            vec!["TRIGGER;RELATED=start:-PT15M"],
            relative("-PT15M", Related::Start),
        ),
        (
            vec!["TRIGGER;RELATED=End:PT5M"],
            relative("PT5M", Related::End),
        ),
        (
            vec!["TRIGGER;VALUE=duration:P1D"],
            relative("P1D", Related::Start),
        ),
        (
            vec!["TRIGGER;VALUE=date-time:19980101T050000Z"],
            Trigger::At(at("1998-01-01T05:00:00Z")),
        ),
    ] {
        let mut all = vec!["ACTION:DISPLAY"];
        all.extend(lines);
        assert_eq!(read(&all).unwrap().trigger(), &trigger);
    }
}

#[test]
fn a_trigger_that_cannot_be_read_is_refused_on_its_line() {
    for trigger in [
        "TRIGGER:15 minutes",
        "TRIGGER:19980101T050000Z",
        "TRIGGER;RELATED=MIDDLE:-PT5M",
        "TRIGGER;VALUE=DATE-TIME:19980101T050000",
        "TRIGGER;VALUE=DATE-TIME:x",
        "TRIGGER;VALUE=DATE:19980101",
        "TRIGGER;VALUE=DATE:19980101T050000Z",
        "TRIGGER;VALUE=PERIOD:19980101T050000Z",
    ] {
        let line = Component::new(ALARM).with_property(Property::read(
            "ACTION".to_owned(),
            Vec::new(),
            "AUDIO".to_owned(),
            on(1),
        ));
        let (name, rest) = trigger.split_once(':').unwrap();
        let mut parts = name.split(';');
        parts.next();
        let params = parts
            .map(|param| {
                let (key, value) = param.split_once('=').unwrap();
                Param::new(key, vec![value.to_owned()])
            })
            .collect();
        let component = line.with_property(Property::read(
            "TRIGGER".to_owned(),
            params,
            rest.to_owned(),
            on(2),
        ));
        let error = Alarm::read(&component).unwrap_err();
        assert_eq!(
            (error.kind(), error.line()),
            ("value", Some(2)),
            "{trigger}"
        );
    }
}

#[test]
fn an_alarm_must_say_what_it_does_and_when_once_each() {
    let begun = Component::begun(ALARM.to_owned(), on(7));
    let error = Alarm::read(&begun).unwrap_err();
    assert_eq!((error.kind(), error.line()), ("value", Some(7)));
    assert_eq!(read(&["TRIGGER:-PT5M"]), Err(("value", None)));
    assert_eq!(read(&["ACTION:AUDIO"]), Err(("value", None)));
    let twice = |name: &str, value: &str| {
        let property =
            |line| Property::read(name.to_owned(), Vec::new(), value.to_owned(), on(line));
        let component = Component::new(ALARM)
            .with_property(property(1))
            .with_property(property(2));
        let error = Alarm::read(&component).unwrap_err();
        (error.kind(), error.line())
    };
    for (name, value) in [
        ("ACTION", "AUDIO"),
        ("TRIGGER", "-PT5M"),
        ("REPEAT", "1"),
        ("DURATION", "PT5M"),
    ] {
        assert_eq!(twice(name, value), ("value", Some(2)), "{name}");
    }
}

#[test]
fn a_repeat_is_a_count_and_a_length_forward_given_together() {
    let alarm = read(&[
        "ACTION:AUDIO",
        "TRIGGER:-PT5M",
        "REPEAT:4",
        "DURATION:PT15M",
    ])
    .unwrap();
    assert_eq!(alarm.repeat(), Some((4, length("PT15M"))));
    let line = |name: &str, value: &str| {
        let component = Component::new(ALARM)
            .with_property(Property::read(
                "ACTION".to_owned(),
                Vec::new(),
                "A".to_owned(),
                on(1),
            ))
            .with_property(Property::read(
                "TRIGGER".to_owned(),
                Vec::new(),
                "PT0S".to_owned(),
                on(2),
            ))
            .with_property(Property::read(
                name.to_owned(),
                Vec::new(),
                value.to_owned(),
                on(3),
            ));
        let error = Alarm::read(&component).unwrap_err();
        (error.kind(), error.line())
    };
    for (name, value) in [
        ("REPEAT", "2"),
        ("DURATION", "PT5M"),
        ("REPEAT", "-1"),
        ("REPEAT", "4294967296"),
        ("DURATION", "-PT5M"),
        ("DURATION", "5M"),
    ] {
        assert_eq!(line(name, value), ("value", Some(3)), "{name}:{value}");
    }
    let backward = Alarm::new(Action::Audio, Trigger::At(Timestamp::UNIX_EPOCH))
        .with_repeat(2, length("-PT5M"));
    assert_eq!(backward.repeat(), Some((2, length("PT5M"))));
}

#[test]
fn an_alarm_keeps_what_it_is_not_typed_by() {
    let alarm = read(&[
        "ACTION:EMAIL",
        "TRIGGER:-PT5M",
        "SUMMARY:a\\, b",
        "SUMMARY:c",
        "DESCRIPTION:d\\ne",
        "DESCRIPTION:f",
        "ATTENDEE:mailto:a@example.com",
    ])
    .unwrap();
    assert_eq!(alarm.action(), &Action::Email);
    assert_eq!(alarm.summary(), Some("a, b"));
    assert_eq!(alarm.description(), Some("d\ne"));
    let kept: Vec<&str> = alarm.extra().iter().map(Property::name).collect();
    assert_eq!(kept, ["SUMMARY", "DESCRIPTION", "ATTENDEE"]);
    assert_eq!(alarm.components(), []);
    assert_eq!(alarm.line(), None);
    let held = Alarm::read(
        &Component::new(ALARM)
            .with_property(Property::raw("ACTION", "AUDIO"))
            .with_property(Property::raw("TRIGGER", "PT0S"))
            .with_component(Component::new("X-NOTE")),
    )
    .unwrap();
    assert_eq!(held.components()[0].name(), "X-NOTE");
}

#[test]
fn an_alarm_is_written_in_one_order_its_typed_parts_first() {
    let alarm = Alarm::new(
        Action::Email,
        Trigger::Relative {
            offset: length("-P2D"),
            related: Related::End,
        },
    )
    .with_property(Property::raw("ATTENDEE", "mailto:a@example.com"))
    .with_description("d")
    .with_summary("s; t")
    .with_repeat(1, length("PT1H"))
    .with_component(Component::new("X-NOTE"));
    let component = alarm.to_component().unwrap();
    let written: Vec<String> = component
        .properties()
        .iter()
        .map(|property| {
            let params: Vec<String> = property
                .params()
                .iter()
                .map(|param| format!(";{}={}", param.name(), param.value()))
                .collect();
            format!(
                "{}{}:{}",
                property.name(),
                params.concat(),
                property.value()
            )
        })
        .collect();
    assert_eq!(
        written,
        [
            "ACTION:EMAIL",
            "TRIGGER;RELATED=END:-P2D",
            "REPEAT:1",
            "DURATION:PT1H",
            "SUMMARY:s\\; t",
            "DESCRIPTION:d",
            "ATTENDEE:mailto:a@example.com",
        ]
    );
    assert_eq!(component.components()[0].name(), "X-NOTE");
    let start = Alarm::new(
        Action::Audio,
        Trigger::Relative {
            offset: length("-PT5M"),
            related: Related::Start,
        },
    );
    let trigger = start.to_component().unwrap();
    assert_eq!(trigger.find("TRIGGER").unwrap().params(), []);
    let moment = Alarm::new(Action::Audio, Trigger::At(at("1998-01-01T05:00:00Z")));
    let written = moment.to_component().unwrap();
    let trigger = written.find("TRIGGER").unwrap();
    assert_eq!(trigger.value(), "19980101T050000Z");
    assert_eq!(trigger.find_param("VALUE").unwrap().value(), "DATE-TIME");
    let error = Alarm::new(Action::Audio, Trigger::At(Timestamp::MIN))
        .to_component()
        .unwrap_err();
    assert_eq!(error.kind(), "year");
}

#[test]
fn nothing_an_alarm_says_is_shown() {
    let alarm = Alarm::new(
        Action::Other("SECRET".to_owned()),
        Trigger::At(Timestamp::UNIX_EPOCH),
    )
    .with_summary("hunter2")
    .with_description("hunter2")
    .with_property(Property::raw("X", "hunter2"));
    let shown = format!("{alarm:?}");
    assert!(
        !shown.contains("hunter2") && !shown.contains("SECRET"),
        "{shown}"
    );
    assert_eq!(
        shown,
        "Alarm { action: Other(..), trigger: At(1970-01-01T00:00:00Z), repeat: None, summary: true, description: true, extra: 1, components: 0, line: None }"
    );
}

#[test]
fn an_alarm_fires_before_the_start_or_after_the_end_and_repeats() {
    let calendar = alarmed(
        "DTSTART:20261224T090000Z\r\nDTEND:20261224T100000Z",
        &[
            "ACTION:AUDIO",
            "TRIGGER;RELATED=END:PT5M",
            "REPEAT:2",
            "DURATION:PT10M",
        ],
    );
    let (fired, cut_short) = fired_at(&calendar, "2026-12-24T00:00:00Z", "2026-12-25T00:00:00Z");
    assert_eq!(
        fired,
        [
            "2026-12-24T10:05:00Z",
            "2026-12-24T10:15:00Z",
            "2026-12-24T10:25:00Z"
        ]
    );
    assert!(!cut_short);
    let alarms = calendar
        .alarms(
            &Window::new(at("2026-12-24T10:10:00Z"), at("2026-12-24T10:25:00Z")),
            |_| None,
        )
        .strict()
        .unwrap();
    let firing = &alarms.fired()[0];
    assert_eq!(alarms.fired().len(), 1);
    assert_eq!(firing.at(), at("2026-12-24T10:15:00Z"));
    assert_eq!(firing.repeat(), 1);
    assert_eq!(firing.index(), 0);
    assert_eq!(firing.alarm().action(), &Action::Audio);
    assert_eq!(firing.event().uid(), Some("a"));
    assert_eq!(
        firing.occurrence().unwrap().starts(),
        at("2026-12-24T09:00:00Z")
    );
}

#[test]
fn a_day_before_is_a_day_on_the_event_s_clock() {
    let calendar = alarmed(
        "DTSTART;TZID=Europe/Amsterdam:20260329T090000",
        &["ACTION:DISPLAY", "TRIGGER:-P1D", "REPEAT:1", "DURATION:P1D"],
    );
    let (fired, _) = fired_at(&calendar, "2026-03-27T00:00:00Z", "2026-03-31T00:00:00Z");
    assert_eq!(fired, ["2026-03-28T08:00:00Z", "2026-03-29T07:00:00Z"]);
    let hours = alarmed(
        "DTSTART;TZID=Europe/Amsterdam:20260329T090000",
        &["ACTION:DISPLAY", "TRIGGER:-PT24H"],
    );
    let (fired, _) = fired_at(&hours, "2026-03-27T00:00:00Z", "2026-03-31T00:00:00Z");
    assert_eq!(fired, ["2026-03-28T07:00:00Z"]);
}

#[test]
fn repeats_before_the_window_are_counted_past() {
    let seconds = alarmed(
        "DTSTART:20261224T090000Z",
        &[
            "ACTION:AUDIO",
            "TRIGGER:-P100D",
            "REPEAT:4294967295",
            "DURATION:PT1S",
        ],
    );
    let alarms = seconds
        .alarms(
            &Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-24T00:00:02Z")),
            |_| None,
        )
        .strict()
        .unwrap();
    let repeats: Vec<u32> = alarms.fired().iter().map(Firing::repeat).collect();
    assert_eq!(repeats, [8_607_600, 8_607_601]);
    let weeks = alarmed(
        "DTSTART:20261224T090000Z",
        &[
            "ACTION:AUDIO",
            "TRIGGER:-P20000W",
            "REPEAT:4294967295",
            "DURATION:P1W",
        ],
    );
    let (fired, _) = fired_at(&weeks, "2026-12-01T00:00:00Z", "2026-12-15T00:00:00Z");
    assert_eq!(fired, ["2026-12-03T09:00:00Z", "2026-12-10T09:00:00Z"]);
    // Two centuries of seconds are more repeats than a count holds.
    let long_ago = alarmed(
        "DTSTART:20261224T090000Z",
        &[
            "ACTION:AUDIO",
            "TRIGGER;VALUE=DATE-TIME:18000101T000000Z",
            "REPEAT:4294967295",
            "DURATION:PT1S",
        ],
    );
    let (fired, _) = fired_at(&long_ago, "2026-12-01T00:00:00Z", "2026-12-15T00:00:00Z");
    assert_eq!(fired, Vec::<String>::new());
}

#[test]
fn repeats_at_once_fire_at_once_and_none_before_the_window() {
    let calendar = alarmed(
        "DTSTART:20261224T090000Z",
        &["ACTION:AUDIO", "TRIGGER:-PT5M", "REPEAT:2", "DURATION:PT0S"],
    );
    let (fired, _) = fired_at(&calendar, "2026-12-24T00:00:00Z", "2026-12-25T00:00:00Z");
    assert_eq!(fired, ["2026-12-24T08:55:00Z"; 3]);
    let (fired, _) = fired_at(&calendar, "2026-12-24T08:56:00Z", "2026-12-25T00:00:00Z");
    assert_eq!(fired, Vec::<String>::new());
}

#[test]
fn a_moment_fires_once_for_every_time_and_a_cancelled_event_never() {
    let calendar = calendar(&[
        "BEGIN:VEVENT",
        "UID:a",
        "DTSTART:20261224T090000Z",
        "RRULE:FREQ=DAILY;COUNT=3",
        "BEGIN:VALARM",
        "ACTION:AUDIO",
        "TRIGGER;VALUE=DATE-TIME:20261224T080000Z",
        "END:VALARM",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:b",
        "STATUS:CANCELLED",
        "DTSTART:20261224T090000Z",
        "BEGIN:VALARM",
        "ACTION:AUDIO",
        "TRIGGER:-PT5M",
        "END:VALARM",
        "BEGIN:VALARM",
        "ACTION:AUDIO",
        "TRIGGER;VALUE=DATE-TIME:20261224T080000Z",
        "END:VALARM",
        "END:VEVENT",
    ]);
    let alarms = calendar
        .alarms(
            &Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-28T00:00:00Z")),
            |_| None,
        )
        .strict()
        .unwrap();
    assert_eq!(alarms.fired().len(), 1);
    assert_eq!(alarms.fired()[0].at(), at("2026-12-24T08:00:00Z"));
    assert!(alarms.fired()[0].occurrence().is_none());
}

#[test]
fn an_alarm_beyond_the_instants_there_are_does_not_fire() {
    let calendar = alarmed(
        "DTSTART:20261224T090000Z",
        &["ACTION:AUDIO", "TRIGGER:-P4294967295D"],
    );
    let (fired, cut_short) = fired_at(&calendar, "2026-12-24T00:00:00Z", "2026-12-25T00:00:00Z");
    assert_eq!(fired, Vec::<String>::new());
    assert!(!cut_short);
    let zone = Zone::Database(TimeZone::UTC);
    assert_eq!(
        shifted(&zone, Timestamp::MAX, length("PT1S"), 1),
        None,
        "past the last instant"
    );
    assert_eq!(
        shifted(&zone, Timestamp::UNIX_EPOCH, length("P1D"), 1),
        Some(at("1970-01-02T00:00:00Z"))
    );
    assert_eq!(shifted(&zone, Timestamp::MIN, length("-P1D"), 1), None);
    assert_eq!(seconds_of(length("-P1DT1S")), -86_401);
}

#[test]
fn past_the_most_firings_the_earliest_are_answered_and_it_says_so() {
    let calendar = alarmed(
        "DTSTART:20261224T090000Z",
        &[
            "ACTION:AUDIO",
            "TRIGGER:-PT5M",
            "REPEAT:4294967295",
            "DURATION:PT0S",
        ],
    );
    let alarms = calendar
        .alarms(
            &Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-25T00:00:00Z")),
            |_| None,
        )
        .strict()
        .unwrap();
    assert_eq!(alarms.fired().len(), MOST_FIRINGS);
    assert!(alarms.cut_short());
    assert_eq!(alarms.fired().last().unwrap().repeat(), 9_999);
    // One past the most held, a repeat at the latest of them is let go, and
    // no later one is worked out: the alarm of the one time, each repeat
    // up to one past the most, and the one let go.
    assert_eq!(alarms.tried, MOST_FIRINGS + 3);
    let exactly = alarmed(
        "DTSTART:20261224T090000Z",
        &[
            "ACTION:AUDIO",
            "TRIGGER:-PT5M",
            "REPEAT:9999",
            "DURATION:PT0S",
        ],
    );
    let alarms = exactly
        .alarms(
            &Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-25T00:00:00Z")),
            |_| None,
        )
        .strict()
        .unwrap();
    assert_eq!(alarms.fired().len(), MOST_FIRINGS);
    assert!(!alarms.cut_short());
    assert_eq!(Alarms::default().fired(), []);
}

#[test]
fn the_earliest_firings_are_answered_whenever_they_are_found() {
    // Four thousand times of three alarms each are found first, and twelve
    // thousand firings in all; an alarm ten days before a later event, and
    // one at a moment, fire before every one of them, and are answered.
    let mut lines = vec![
        "BEGIN:VEVENT",
        "UID:a",
        "DTSTART:20261224T000000Z",
        "RRULE:FREQ=MINUTELY;COUNT=4000",
    ];
    for _ in 0..3 {
        lines.extend(["BEGIN:VALARM", "ACTION:AUDIO", "TRIGGER:PT0S", "END:VALARM"]);
    }
    lines.extend([
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:b",
        "DTSTART:20270101T000000Z",
        "BEGIN:VALARM",
        "ACTION:AUDIO",
        "TRIGGER:-P10D",
        "END:VALARM",
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:c",
        "BEGIN:VALARM",
        "ACTION:AUDIO",
        "TRIGGER;VALUE=DATE-TIME:20261223T000000Z",
        "END:VALARM",
        "END:VEVENT",
    ]);
    let alarms = calendar(&lines)
        .alarms(
            &Window::new(at("2026-12-20T00:00:00Z"), at("2027-01-10T00:00:00Z")),
            |_| None,
        )
        .strict()
        .unwrap();
    let fired = alarms.fired();
    assert_eq!(fired.len(), MOST_FIRINGS);
    assert!(alarms.cut_short());
    let first: Vec<(String, Option<&str>, usize)> = fired
        .iter()
        .take(3)
        .map(|firing| {
            (
                firing.at().to_string(),
                firing.event().uid(),
                firing.index(),
            )
        })
        .collect();
    assert_eq!(
        first,
        [
            ("2026-12-22T00:00:00Z".to_owned(), Some("b"), 0),
            ("2026-12-23T00:00:00Z".to_owned(), Some("c"), 0),
            ("2026-12-24T00:00:00Z".to_owned(), Some("a"), 0)
        ]
    );
    // The 9,998 earliest of the minutes' firings: 3,332 minutes of three,
    // and two of the 3,333rd, those of its first two alarms.
    let last = fired.last().unwrap();
    assert_eq!(last.at(), at("2026-12-26T07:32:00Z"));
    assert_eq!(last.index(), 1);
}

#[test]
fn an_expansion_cut_short_cuts_the_alarms_short() {
    let calendar = alarmed(
        "DTSTART:20260101T000000Z\r\nRRULE:FREQ=MINUTELY",
        &["ACTION:AUDIO", "TRIGGER:PT0S"],
    );
    let (fired, cut_short) = fired_at(&calendar, "2026-01-01T00:00:00Z", "2027-01-01T00:00:00Z");
    // As many as the expansion answers, none past the most of their own.
    assert!(cut_short);
    assert_eq!(fired.len(), MOST_FIRINGS);
}

#[test]
fn a_calendar_whose_events_cannot_be_read_has_no_alarms() {
    let calendar = alarmed("DTSTART:20261224T090000Z", &["ACTION:AUDIO"]);
    let error = calendar
        .alarms(
            &Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-25T00:00:00Z")),
            |_| None,
        )
        .strict()
        .unwrap_err();
    assert_eq!(error.kind(), "value");
}

#[test]
fn a_repeat_past_the_last_instant_is_never_reached() {
    let calendar = alarmed(
        "DTSTART:99991201T000000Z",
        &[
            "ACTION:AUDIO",
            "TRIGGER:PT0S",
            "REPEAT:1",
            "DURATION:P1000W",
        ],
    );
    let (fired, cut_short) = fired_at(&calendar, "9999-11-01T00:00:00Z", "9999-12-30T22:00:00Z");
    assert_eq!(fired, ["9999-12-01T00:00:00Z"]);
    assert!(!cut_short);
}

#[test]
fn every_firing_of_an_alarm_shares_it() {
    let description = format!("DESCRIPTION:{}", "d".repeat(100_000));
    let calendar = alarmed(
        "DTSTART:20260101T090000Z\r\nRRULE:FREQ=DAILY",
        &["ACTION:DISPLAY", "TRIGGER:-PT15M", description.as_str()],
    );
    let alarms = calendar
        .alarms(
            &Window::new(at("2026-01-01T00:00:00Z"), at("2027-01-01T00:00:00Z")),
            |_| None,
        )
        .strict()
        .unwrap();
    assert_eq!(alarms.fired().len(), 365);
    // One alarm of 100,000 bytes is held for the 365, and nothing else
    // holds it.
    let first = &alarms.fired()[0].alarm;
    assert!(
        alarms
            .fired()
            .iter()
            .all(|firing| Arc::ptr_eq(&firing.alarm, first))
    );
    assert_eq!(Arc::strong_count(first), 365);
}

/// An event on the 1st of January 2026 with `before` alarms a day before
/// it, which fire before the window; a daily event from the 2nd with an
/// alarm 5,000 days before each time and `more` alarms at each time; and an
/// event with an alarm at noon on the 1st.
fn many_alarms(before: usize, more: usize) -> Calendar {
    let mut lines = vec!["BEGIN:VEVENT", "UID:c", "DTSTART:20260101T000000Z"];
    for _ in 0..before {
        lines.extend(["BEGIN:VALARM", "ACTION:AUDIO", "TRIGGER:-P1D", "END:VALARM"]);
    }
    lines.extend([
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:a",
        "DTSTART:20260102T000000Z",
        "RRULE:FREQ=DAILY",
        "BEGIN:VALARM",
        "ACTION:AUDIO",
        "TRIGGER:-P5000D",
        "END:VALARM",
    ]);
    for _ in 0..more {
        lines.extend(["BEGIN:VALARM", "ACTION:AUDIO", "TRIGGER:PT0S", "END:VALARM"]);
    }
    lines.extend([
        "END:VEVENT",
        "BEGIN:VEVENT",
        "UID:b",
        "DTSTART:20260601T000000Z",
        "BEGIN:VALARM",
        "ACTION:AUDIO",
        "TRIGGER;VALUE=DATE-TIME:20260101T120000Z",
        "END:VALARM",
        "END:VEVENT",
    ]);
    calendar(&lines)
}

#[test]
fn a_time_of_an_event_looks_at_the_alarms_set_from_it_alone() {
    let text = [
        "BEGIN:VEVENT",
        "DTSTART:20260102T000000Z",
        "BEGIN:VALARM",
        "ACTION:AUDIO",
        "TRIGGER;VALUE=DATE-TIME:20260101T000000Z",
        "END:VALARM",
        "BEGIN:VALARM",
        "ACTION:AUDIO",
        "TRIGGER;RELATED=END:-PT5M",
        "END:VALARM",
        "END:VEVENT",
    ];
    let events = calendar(&text).events().strict().unwrap();
    let event = events.first().unwrap();
    let apart = Apart::of(event);
    let shared = |index: usize| Arc::new(event.alarms().get(index).unwrap().clone());
    assert_eq!(
        apart,
        Apart {
            from_a_time: vec![(1, shared(1), length("-PT5M"), Related::End)],
            at_a_moment: vec![(0, shared(0), at("2026-01-01T00:00:00Z"))],
        }
    );
}

#[test]
fn the_instants_worked_out_for_alarms_are_bounded_in_the_window_or_not() {
    // The 5,003 times from the 2nd up to 5,003 days on are expanded, and
    // the one 5,000 days on is the one whose alarm fires on the 1st.
    let window = Window::new(at("2026-01-01T00:00:00Z"), at("2026-01-02T00:00:00Z"));
    let some = many_alarms(0, 50)
        .alarms(&window, |_| None)
        .strict()
        .unwrap();
    let at_once: Vec<String> = some
        .fired()
        .iter()
        .map(|firing| firing.at().to_string())
        .collect();
    assert_eq!(at_once, ["2026-01-01T00:00:00Z", "2026-01-01T12:00:00Z"]);
    assert!(!some.cut_short());
    // Each time's 51 alarms are two instants each: the first and the one
    // repeat looked at. The alarm at noon is one.
    assert_eq!(some.tried, 5_003 * 51 * 2 + 1);
    // With 101 alarms to each time, the 4,999 times before that one take
    // more than may be worked out, so it is never reached, nor is noon:
    // the one past the most stops the times, and noon is asked for alone.
    let many = many_alarms(0, 100)
        .alarms(&window, |_| None)
        .strict()
        .unwrap();
    assert_eq!(many.fired(), []);
    assert!(many.cut_short());
    assert_eq!(many.tried, MOST_FIRINGS_TRIED + 2);
    // The tries go in pairs, an alarm and its repeat, so the last that may
    // be worked out is placed on the one that fires: 99 alarms a day
    // before the 1st and 4,999 times of 100 alarms take 999,998, and the
    // alarm of the next time and its repeat are the last two.
    let last = many_alarms(99, 99)
        .alarms(&window, |_| None)
        .strict()
        .unwrap();
    let at_last: Vec<String> = last
        .fired()
        .iter()
        .map(|firing| firing.at().to_string())
        .collect();
    assert_eq!(at_last, ["2026-01-01T00:00:00Z"]);
    assert!(last.cut_short());
    assert_eq!(last.tried, MOST_FIRINGS_TRIED + 2);
}

#[test]
fn the_alarms_of_an_event_that_cannot_be_read_do_not_fire() {
    let event = |start: &str| {
        format!(
            "BEGIN:VEVENT\r\nUID:{start}\r\n{start}\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\n\
             TRIGGER;VALUE=DATE-TIME:20261224T080000Z\r\nEND:VALARM\r\nEND:VEVENT\r\n"
        )
    };
    let text = format!(
        "BEGIN:VCALENDAR\r\n{}{}{}END:VCALENDAR\r\n",
        event("DTSTART;TZID=Nowhere:20261224T090000"),
        event("DTSTART:20261224T090000Z"),
        event("DTSTART:tomorrow"),
    );
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let window = Window::new(at("2026-12-24T00:00:00Z"), at("2026-12-25T00:00:00Z"));
    let alarms = calendar.alarms(&window, |_| None);
    let events: Vec<_> = alarms
        .fired()
        .iter()
        .map(|each| each.event().uid())
        .collect();
    assert_eq!(events, [Some("DTSTART:20261224T090000Z")]);
    let unread: Vec<_> = alarms.unread().iter().map(Error::kind).collect();
    assert_eq!(unread, ["zone", "value"]);
    assert_eq!(alarms.clone().strict().unwrap_err(), alarms.unread()[0]);
}

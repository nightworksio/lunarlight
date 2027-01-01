use jiff::Timestamp;
use jiff::civil::date;

use super::*;
use crate::{Duration, Status, Transparency, When};

fn now() -> Timestamp {
    "2026-12-03T10:00:00Z".parse().unwrap()
}

fn moment(text: &str) -> When {
    When::Utc(text.parse().unwrap())
}

#[test]
fn a_file_is_written_in_one_fixed_order_with_crlf_line_ends_the_frame_first() {
    let event = Event::new("a@example.nl", now())
        .with_start(moment("2026-12-24T09:00:00Z"))
        .with_end(moment("2026-12-24T10:00:00Z"))
        .with_summary("Kerst; borrel")
        .with_description("Regel 1\n\nRegel 2")
        .with_location("Zaal, boven")
        .with_url("https://example.nl/x")
        .with_status(Status::Confirmed);
    let file = Calendar::new("-//Voorbeeld//Website//NL")
        .with_property(Property::raw("METHOD", "PUBLISH"))
        .with_property(Property::text("X-WR-CALNAME", "Agenda"))
        .with_event(&event)
        .unwrap()
        .write()
        .unwrap();
    assert_eq!(
        file,
        [
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            "PRODID:-//Voorbeeld//Website//NL",
            "METHOD:PUBLISH",
            "X-WR-CALNAME:Agenda",
            "BEGIN:VEVENT",
            "UID:a@example.nl",
            "DTSTAMP:20261203T100000Z",
            "DTSTART:20261224T090000Z",
            "DTEND:20261224T100000Z",
            "SUMMARY:Kerst\\; borrel",
            "DESCRIPTION:Regel 1\\n\\nRegel 2",
            "LOCATION:Zaal\\, boven",
            "URL:https://example.nl/x",
            "STATUS:CONFIRMED",
            "END:VEVENT",
            "END:VCALENDAR",
            "",
        ]
        .join("\r\n")
    );
}

#[test]
fn an_absent_property_is_left_out_an_empty_one_is_written_empty() {
    let event = Event::new("u", now())
        .with_start(moment("2026-12-03T10:00:00Z"))
        .with_summary("t")
        .with_description("");
    let file = Calendar::new("p")
        .with_event(&event)
        .unwrap()
        .write()
        .unwrap();
    assert!(file.contains("\r\nDESCRIPTION:\r\n"));
    for absent in [
        "LOCATION",
        "URL:",
        "STATUS",
        "X-WR-CALNAME",
        "METHOD",
        "DTEND",
    ] {
        assert!(!file.contains(absent), "{absent}");
    }
}

#[test]
fn a_day_is_a_whole_day_item_and_a_move_raises_its_sequence() {
    let event = Event::new("u", now())
        .with_sequence(2)
        .with_start(When::Date(date(2026, 12, 31)))
        .with_end(When::Date(date(2027, 1, 1)))
        .with_summary("a\n\nb")
        .with_transparency(Transparency::Opaque);
    let file = Calendar::new("p")
        .with_property(Property::raw("CALSCALE", "GREGORIAN"))
        .with_property(Property::raw("METHOD", "CANCEL"))
        .with_event(&event)
        .unwrap()
        .write()
        .unwrap();
    let lines: Vec<&str> = file.split("\r\n").collect();
    assert_eq!(
        lines[..5],
        [
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            "PRODID:p",
            "CALSCALE:GREGORIAN",
            "METHOD:CANCEL"
        ]
    );
    for line in [
        "DTSTART;VALUE=DATE:20261231",
        "DTEND;VALUE=DATE:20270101",
        "SUMMARY:a\\n\\nb",
        "SEQUENCE:2",
        "TRANSP:OPAQUE",
    ] {
        assert!(lines.contains(&line), "{line}");
    }
}

#[test]
fn a_text_typed_by_a_person_never_starts_a_property_of_its_own() {
    let event = Event::new("u\r\nATTENDEE:x", now())
        .with_start(moment("2026-12-03T10:00:00Z"))
        .with_summary("t\r\nATTENDEE:mailto:x@y.nl")
        .with_location("Naam\r\nMETHOD:REQUEST")
        .with_property(Property::text("X-NOTE", "n\rX-EVIL:2"))
        .with_property(
            Property::raw("ORGANIZER", "mailto:o@y.nl").with_param("CN", ["o\nX-EVIL:3"]),
        );
    let file = Calendar::new("p\r\nX-EVIL:1")
        .with_property(Property::raw("METHOD", "PUBLISH"))
        .with_event(&event)
        .unwrap()
        .write()
        .unwrap();
    let names: Vec<&str> = file
        .split("\r\n")
        .filter(|line| !line.is_empty() && !line.starts_with(' '))
        .map(|line| line.split([':', ';']).next().unwrap())
        .collect();
    assert!(!names.contains(&"ATTENDEE"));
    assert!(!names.contains(&"X-EVIL"));
    assert_eq!(names.iter().filter(|name| **name == "METHOD").count(), 1);
    assert_eq!(file.replace("\r\n", "").matches('\n').count(), 0);
    assert_eq!(file.replace("\r\n", "").matches('\r').count(), 0);
    let read = Calendar::read(file.as_bytes(), Limits::new()).unwrap();
    let event = &read.events().strict().unwrap()[0];
    assert_eq!(event.uid(), Some("u\nATTENDEE:x"));
    assert_eq!(event.location(), Some("Naam\nMETHOD:REQUEST"));
    let organizer = event
        .extra()
        .iter()
        .find(|property| property.name() == "ORGANIZER")
        .unwrap();
    assert_eq!(organizer.find_param("CN").unwrap().value(), "o\nX-EVIL:3");
}

#[test]
fn a_url_with_a_line_break_is_refused_rather_than_written() {
    let event = Event::new("u", now()).with_url("https://x\r\nX-EVIL:3");
    let error = Calendar::new("p")
        .with_event(&event)
        .unwrap()
        .write()
        .unwrap_err();
    assert_eq!(error.kind(), "control");
    assert_eq!(error.line(), None);
}

#[test]
fn what_is_written_reads_back_as_it_was() {
    let event = Event::new("a@example.com", now())
        .with_start(When::Zoned {
            wall: jiff::civil::datetime(2027, 3, 6, 10, 0, 0, 0),
            zone: "Europe/Amsterdam".to_owned(),
        })
        .with_duration(Duration::parse("PT30M").unwrap())
        .with_summary(&format!("Bezichtiging {}", "é".repeat(80)))
        .with_status(Status::Tentative)
        .with_transparency(Transparency::Transparent)
        .with_sequence(7);
    let file = Calendar::new("p")
        .with_event(&event)
        .unwrap()
        .write()
        .unwrap();
    let read = Calendar::read(file.as_bytes(), Limits::new())
        .unwrap()
        .events()
        .strict()
        .unwrap();
    let back = read[0].clone();
    assert_eq!(back.uid(), event.uid());
    assert_eq!(back.start(), event.start());
    assert_eq!(back.duration(), event.duration());
    assert_eq!(back.summary(), event.summary());
    assert_eq!(back.status(), event.status());
    assert_eq!(back.transparency(), event.transparency());
    assert_eq!(back.sequence(), event.sequence());
    assert_eq!(back.stamp(), event.stamp());
    assert_eq!(back.extra(), []);
}

#[test]
fn one_calendar_is_read_and_more_are_refused_where_the_second_begins() {
    let one = "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n";
    assert!(Calendar::read(one.as_bytes(), Limits::new()).is_ok());
    let two = format!("{one}{one}");
    let error = Calendar::read(two.as_bytes(), Limits::new()).unwrap_err();
    assert_eq!((error.kind(), error.line()), ("several", Some(3)));
    assert_eq!(
        Calendar::read_all(two.as_bytes(), Limits::new())
            .unwrap()
            .len(),
        2
    );
    let error = Calendar::read(b"", Limits::new()).unwrap_err();
    assert_eq!(error.kind(), "empty");
}

#[test]
fn only_events_are_read_as_events() {
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nEND:VTODO\r\nBEGIN:VEVENT\r\nUID:1\r\nEND:VEVENT\r\nEND:VCALENDAR";
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let events = calendar.events().strict().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].uid(), Some("1"));
    assert_eq!(calendar.component().components().len(), 2);
    let written = Calendar::new("p").with_component(calendar.component().components()[0].clone());
    assert!(
        written
            .write()
            .unwrap()
            .contains("BEGIN:VTODO\r\nEND:VTODO\r\n")
    );
}

#[test]
fn nothing_a_calendar_says_is_shown() {
    let calendar = Calendar::new("secret product");
    assert_eq!(
        format!("{calendar:?}"),
        "Calendar(Component { name: \"VCALENDAR\", properties: 2, components: 0, line: None })"
    );
}

#[test]
fn the_zones_a_calendar_is_given_are_in_the_order_of_their_names_in_utf8() {
    // U+FF61 is EF BD A1 in UTF-8 and U+1F600 is F0 9F 98 80, though its first unit in UTF-16 is
    // the lower, D83D.
    let zoned = |hour, zone: &str| When::Zoned {
        wall: jiff::civil::datetime(2026, 1, 5, hour, 0, 0, 0),
        zone: zone.to_owned(),
    };
    let event = Event::new("a", now())
        .with_start(zoned(9, "\u{1F600}"))
        .with_end(zoned(10, "\u{FF61}"));
    let calendar = Calendar::new("p")
        .with_event(&event)
        .unwrap()
        .with_time_zones(|_| TimeZone::get("Europe/Amsterdam").ok())
        .unwrap();
    let named: Vec<String> = calendar
        .component()
        .components()
        .iter()
        .filter_map(|component| component.find("TZID").map(Property::as_text))
        .collect();
    assert_eq!(named, ["\u{FF61}", "\u{1F600}"]);
}

#[test]
fn the_events_that_can_be_read_are_given_with_why_the_others_are_not() {
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nEND:VEVENT\r\n\
                BEGIN:VEVENT\r\nDTSTART:x\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\n\
                UID:3\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let events = calendar.events();
    let read: Vec<_> = events.events().iter().map(Event::uid).collect();
    assert_eq!(read, [Some("1"), Some("3")]);
    let [error] = events.unread() else {
        panic!("one event cannot be read")
    };
    assert_eq!((error.kind(), error.line()), ("value", Some(6)));
    let error = *error;
    assert_eq!(events.strict(), Err(error));
}

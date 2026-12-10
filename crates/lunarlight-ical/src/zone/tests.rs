use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::date;
use jiff::tz::TimeZone;

use super::{Transition, Zone, Zones, offset};
use crate::{Calendar, Limits};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// A zone an hour ahead of UTC that goes two hours ahead from the 29th of
/// March 2026 at two, and back on the 25th of October at three.
fn summer() -> Zone {
    let first = at("2025-01-01T00:00:00Z").as_second();
    let spring = at("2026-03-29T01:00:00Z").as_second();
    let autumn = at("2026-10-25T01:00:00Z").as_second();
    Zone::Defined(Arc::from(vec![
        Transition {
            at: first,
            from: 3600,
            to: 3600,
        },
        Transition {
            at: spring,
            from: 3600,
            to: 7200,
        },
        Transition {
            at: autumn,
            from: 7200,
            to: 3600,
        },
    ]))
}

#[test]
fn an_offset_is_read_as_a_vtimezone_writes_it() {
    for (text, seconds) in [
        ("+0100", Some(3600)),
        ("-0330", Some(-12_600)),
        ("+002032", Some(1232)),
        ("+0000", Some(0)),
        ("-0000", None),
        ("-000000", None),
        ("0100", None),
        ("+01", None),
        ("+2400", None),
        ("+0160", None),
        ("+010060", None),
        ("+01a0", None),
        ("", None),
    ] {
        assert_eq!(offset(text), seconds, "{text}");
    }
}

#[test]
fn a_defined_zone_reads_a_gap_shifted_and_a_fold_the_first_time() {
    let zone = summer();
    let wall = |hour, minute| date(2026, 3, 29).at(hour, minute, 0, 0);
    assert_eq!(zone.instant(wall(1, 30)), Some(at("2026-03-29T00:30:00Z")));
    assert_eq!(zone.instant(wall(2, 30)), Some(at("2026-03-29T01:30:00Z")));
    assert_eq!(zone.instant(wall(3, 30)), Some(at("2026-03-29T01:30:00Z")));
    let fold = date(2026, 10, 25).at(2, 30, 0, 0);
    assert_eq!(zone.instant(fold), Some(at("2026-10-25T00:30:00Z")));
    assert_eq!(zone.wall(at("2026-10-25T01:30:00Z")), Some(fold));
    // Before its first change, a zone is at the offset that change is from.
    assert_eq!(
        zone.instant(date(2020, 1, 1).at(0, 0, 0, 0)),
        Some(at("2019-12-31T23:00:00Z"))
    );
    let database = Zone::Database(TimeZone::UTC);
    assert_eq!(
        database.wall(at("2026-01-01T00:00:00Z")),
        Some(date(2026, 1, 1).at(0, 0, 0, 0))
    );
}

#[test]
fn a_zone_is_the_file_s_then_the_caller_s_then_none() {
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:Here\r\nBEGIN:STANDARD\r\n\
                DTSTART:19700101T000000\r\nTZOFFSETFROM:+0300\r\nTZOFFSETTO:+0300\r\n\
                RDATE;VALUE=PERIOD:19800101T000000/PT1H\r\nRDATE:19900101T000000Z\r\n\
                END:STANDARD\r\nBEGIN:X-OTHER\r\nEND:X-OTHER\r\nEND:VTIMEZONE\r\n\
                BEGIN:VTIMEZONE\r\nEND:VTIMEZONE\r\nEND:VCALENDAR\r\n";
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let lookup = |name: &str| (name == "There").then_some(TimeZone::UTC);
    let mut zones = Zones::new(calendar.component(), &lookup, 0, 30_000);
    let here = zones.get("Here").unwrap().unwrap().clone();
    assert_eq!(
        here.instant(date(2026, 1, 1).at(3, 0, 0, 0)),
        Some(at("2026-01-01T00:00:00Z"))
    );
    assert!(matches!(zones.get("There"), Ok(Some(Zone::Database(_)))));
    assert!(matches!(zones.get("Nowhere"), Ok(None)));
    assert!(!zones.cut_short);
}

#[test]
fn a_definition_that_cannot_be_read_is_refused_on_its_line() {
    for (observance, line) in [
        (
            "DTSTART:19700101T000000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:x",
            7,
        ),
        (
            "DTSTART:19700101\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0100",
            5,
        ),
        (
            "DTSTART:19700101T000000Z\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0100",
            5,
        ),
        ("DTSTART:19700101T000000\r\nTZOFFSETTO:+0100", 4),
        (
            "DTSTART:19700101T000000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0100\r\nRDATE:x",
            8,
        ),
        (
            "DTSTART:19700101T000000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0100\r\nRDATE;VALUE=DATE:19800101",
            8,
        ),
        (
            "DTSTART:19700101T000000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0100\r\nRRULE:FREQ=NEVER",
            8,
        ),
    ] {
        let text = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTIMEZONE\r\nBEGIN:STANDARD\r\n{observance}\r\n\
             END:STANDARD\r\nTZID:Here\r\nEND:VTIMEZONE\r\nEND:VCALENDAR\r\n"
        );
        let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
        let lookup = |_: &str| None;
        let mut zones = Zones::new(calendar.component(), &lookup, 0, 30_000);
        let error = zones.get("Here").unwrap_err();
        assert_eq!(
            (error.kind(), error.line()),
            ("value", Some(line)),
            "{observance}"
        );
    }
}

#[test]
fn a_rule_of_a_zone_walked_past_a_cycle_says_so() {
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:Here\r\nBEGIN:DAYLIGHT\r\n\
                DTSTART:16010101T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\n\
                RRULE:FREQ=YEARLY;COUNT=1000;BYMONTH=3;BYDAY=-1SU\r\nEND:DAYLIGHT\r\n\
                BEGIN:STANDARD\r\nDTSTART:16010101T030000\r\nTZOFFSETFROM:+0200\r\n\
                TZOFFSETTO:+0100\r\nRRULE:FREQ=YEARLY;UNTIL=19991231T000000Z;BYMONTH=10;BYDAY=-1SU\r\n\
                END:STANDARD\r\nEND:VTIMEZONE\r\nEND:VCALENDAR\r\n";
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let lookup = |_: &str| None;
    let today = crate::days::from_civil(2026, 1, 1);
    let mut zones = Zones::new(
        calendar.component(),
        &lookup,
        today,
        today.saturating_add(30),
    );
    let here = zones.get("Here").unwrap().unwrap().clone();
    assert!(zones.cut_short);
    // Its changes are those of the 400 years walked: the last in March 2000.
    assert_eq!(
        here.instant(date(2000, 6, 1).at(0, 0, 0, 0)),
        Some(at("2000-05-31T22:00:00Z"))
    );
}

#[test]
fn a_rule_of_a_zone_ends_at_an_until_written_as_a_wall_clock() {
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:Here\r\nBEGIN:DAYLIGHT\r\n\
                DTSTART:19700329T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\n\
                RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU;UNTIL=20100101T000000\r\nEND:DAYLIGHT\r\n\
                BEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nTZOFFSETFROM:+0200\r\n\
                TZOFFSETTO:+0100\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\n\
                END:STANDARD\r\nEND:VTIMEZONE\r\nEND:VCALENDAR\r\n";
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let lookup = |_: &str| None;
    let mut zones = Zones::new(
        calendar.component(),
        &lookup,
        crate::days::from_civil(2004, 1, 1),
        crate::days::from_civil(2016, 1, 1),
    );
    let here = zones.get("Here").unwrap().unwrap().clone();
    assert_eq!(
        here.instant(date(2009, 6, 1).at(0, 0, 0, 0)),
        Some(at("2009-05-31T22:00:00Z"))
    );
    // No summer after the last one before the end of 2009.
    assert_eq!(
        here.instant(date(2010, 6, 1).at(0, 0, 0, 0)),
        Some(at("2010-05-31T23:00:00Z"))
    );
}

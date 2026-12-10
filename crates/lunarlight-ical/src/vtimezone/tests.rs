use jiff::tz::TimeZone;

use super::{offset_written, time_zone, years_named};
use crate::{Calendar, Limits, Property};

#[test]
fn an_offset_is_written_to_the_minute_or_the_second() {
    assert_eq!(offset_written(3600), "+0100");
    assert_eq!(offset_written(-12_600), "-0330");
    assert_eq!(offset_written(1172), "+001932");
    assert_eq!(offset_written(0), "+0000");
}

#[test]
fn a_year_outside_four_digits_is_refused() {
    let zone = TimeZone::get("Europe/Amsterdam").unwrap();
    for years in [-1..=2026, 2026..=10_000] {
        assert_eq!(
            time_zone("Europe/Amsterdam", &zone, years)
                .unwrap_err()
                .kind(),
            "year"
        );
    }
    let last = time_zone(
        "Asia/Tokyo",
        &TimeZone::get("Asia/Tokyo").unwrap(),
        9999..=9999,
    )
    .unwrap();
    assert_eq!(last.components().len(), 1);
}

#[test]
fn the_years_of_each_zone_are_those_its_times_are_written_in() {
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;TZID=A:20260101T090000\r\n\
                RRULE:FREQ=DAILY;UNTIL=20281231T000000Z\r\nRRULE:FREQ=DAILY;COUNT=2\r\n\
                RDATE;TZID=B:20240101T090000,x\r\nEXDATE;TZID=B:20250101T090000\r\n\
                RDATE;VALUE=PERIOD;TZID=C:20300101T090000/PT1H\r\nX-TIME;TZID=D:not-a-time\r\n\
                END:VEVENT\r\nBEGIN:VTODO\r\nDTSTART;TZID=E:20260101T090000\r\nEND:VTODO\r\n\
                END:VCALENDAR\r\n";
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let years: Vec<(String, (i16, i16))> = years_named(calendar.component()).into_iter().collect();
    assert_eq!(
        years,
        [
            ("A".to_owned(), (2026, 2028)),
            ("B".to_owned(), (2024, 2025)),
            ("C".to_owned(), (2030, 2030)),
        ]
    );
}

#[test]
fn a_change_of_name_alone_is_no_change_of_the_clocks() {
    // From February 1968 to October 1971 the clocks of Britain stayed an
    // hour ahead of GMT all year: summer time, then standard time, at the
    // same offset.
    let london = TimeZone::get("Europe/London").unwrap();
    let written = time_zone("Europe/London", &london, 1968..=1971).unwrap();
    let observed: Vec<(&str, Option<&str>, Option<&str>)> = written
        .components()
        .iter()
        .map(|observance| {
            let value = |name: &str| observance.find(name).map(Property::value);
            (observance.name(), value("DTSTART"), value("TZOFFSETTO"))
        })
        .collect();
    assert_eq!(
        observed,
        [
            ("STANDARD", Some("19680101T000000"), Some("+0000")),
            ("DAYLIGHT", Some("19680218T020000"), Some("+0100")),
            ("STANDARD", Some("19711031T030000"), Some("+0000")),
        ]
    );
}

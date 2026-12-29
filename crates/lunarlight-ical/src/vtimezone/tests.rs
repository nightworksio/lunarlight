use jiff::tz::TimeZone;

use super::{observance, offset_written, time_zone, years_named};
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

#[test]
fn the_times_an_observance_happens_again_are_written_a_bounded_number_to_a_line() {
    let wall = jiff::civil::datetime(2026, 3, 29, 2, 0, 0, 0);
    let most = crate::MOST_VALUES_OF_A_PROPERTY;
    for (again, counts) in [
        (0, vec![]),
        (most, vec![most]),
        (most.checked_add(1).unwrap(), vec![most, 1]),
        (
            most.checked_mul(2)
                .and_then(|two| two.checked_add(1))
                .unwrap(),
            vec![most, most, 1],
        ),
    ] {
        let walls = vec![wall; again];
        let written = observance(wall, 3600, 7200, &walls).unwrap();
        let listed: Vec<usize> = written
            .find_all("RDATE")
            .map(|rdate| rdate.value().split(',').count())
            .collect();
        assert_eq!(listed, counts, "{again}");
    }
}

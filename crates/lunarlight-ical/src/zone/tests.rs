use jiff::Timestamp;
use jiff::civil::date;
use jiff::tz::TimeZone;

use super::{Transition, Zone, Zones, offset};
use crate::walk::{Budget, MOST_TIMES_OF_AN_EXPANSION};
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
    Zone::defined(vec![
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
    ])
}

#[test]
fn an_offset_is_read_as_a_vtimezone_writes_it() {
    for (text, seconds) in [
        ("+0100", Some(3600)),
        ("-0330", Some(-12_600)),
        ("+002032", Some(1232)),
        ("+0000", Some(0)),
        ("+2359", Some(86_340)),
        ("+235959", Some(86_399)),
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
    // The edges of the gap: its first second is shifted, the one after it
    // is the clock's own.
    assert_eq!(zone.instant(wall(2, 0)), Some(at("2026-03-29T01:00:00Z")));
    assert_eq!(zone.instant(wall(3, 0)), Some(at("2026-03-29T01:00:00Z")));
    assert_eq!(
        zone.instant(date(2026, 3, 29).at(1, 59, 59, 0)),
        Some(at("2026-03-29T00:59:59Z"))
    );
    let fold = date(2026, 10, 25).at(2, 30, 0, 0);
    assert_eq!(zone.instant(fold), Some(at("2026-10-25T00:30:00Z")));
    assert_eq!(zone.wall(at("2026-10-25T00:30:00Z")), Some(fold));
    assert_eq!(zone.wall(at("2026-10-25T01:30:00Z")), Some(fold));
    // The edges of the fold: its first second is the first time, the one
    // after it the clock's own.
    let autumn = |hour, minute, second| date(2026, 10, 25).at(hour, minute, second, 0);
    assert_eq!(
        zone.instant(autumn(2, 0, 0)),
        Some(at("2026-10-25T00:00:00Z"))
    );
    assert_eq!(
        zone.instant(autumn(3, 0, 0)),
        Some(at("2026-10-25T02:00:00Z"))
    );
    assert_eq!(zone.wall(at("2026-10-25T01:00:00Z")), Some(autumn(2, 0, 0)));
    assert_eq!(
        zone.wall(at("2026-10-25T00:59:59Z")),
        Some(autumn(2, 59, 59))
    );
    // A change more than two days from a clock is no offset it is read
    // with.
    assert_eq!(
        zone.instant(date(2026, 3, 31).at(12, 0, 0, 0)),
        Some(at("2026-03-31T10:00:00Z"))
    );
    assert_eq!(
        zone.instant(date(2026, 10, 27).at(12, 0, 0, 0)),
        Some(at("2026-10-27T11:00:00Z"))
    );
    // Before its first change, a zone is at the offset that change is from.
    assert_eq!(
        zone.instant(date(2020, 1, 1).at(0, 0, 0, 0)),
        Some(at("2019-12-31T23:00:00Z"))
    );
    assert_eq!(
        zone.wall(at("2019-12-31T23:00:00Z")),
        Some(date(2020, 1, 1).at(0, 0, 0, 0))
    );
    let database = Zone::Database(TimeZone::UTC);
    assert_eq!(
        database.wall(at("2026-01-01T00:00:00Z")),
        Some(date(2026, 1, 1).at(0, 0, 0, 0))
    );
}

/// A zone of the changes, each an instant, the offset it is from and the
/// one it is to, in hours.
fn changes(changes: &[(&str, i64, i64)]) -> Zone {
    Zone::defined(
        changes
            .iter()
            .map(|&(text, from, to)| Transition {
                at: at(text).as_second(),
                from: from.saturating_mul(3600),
                to: to.saturating_mul(3600),
            })
            .collect(),
    )
}

#[test]
fn a_fold_and_a_gap_of_two_hours_are_read_as_those_of_one() {
    // A zone that goes from three hours ahead to one hour ahead and back a
    // day later: a fold of two hours, then a gap of two.
    let zone = changes(&[
        ("2024-12-31T21:00:00Z", 3, 3),
        ("2026-03-01T00:00:00Z", 3, 1),
        ("2026-03-02T00:00:00Z", 1, 3),
    ]);
    let wall = |day, hour, minute| date(2026, 3, day).at(hour, minute, 0, 0);
    assert_eq!(
        zone.instant(wall(1, 2, 0)),
        Some(at("2026-02-28T23:00:00Z"))
    );
    assert_eq!(
        zone.instant(wall(1, 1, 30)),
        Some(at("2026-02-28T22:30:00Z"))
    );
    assert_eq!(
        zone.instant(wall(2, 2, 0)),
        Some(at("2026-03-02T01:00:00Z"))
    );
    assert_eq!(
        zone.instant(wall(2, 3, 0)),
        Some(at("2026-03-02T00:00:00Z"))
    );
}

#[test]
fn a_fold_is_read_by_the_offset_of_the_change_it_follows_whatever_the_changes_far_off_are() {
    // The fold of the first change, from one to three on the first of
    // March, is read with the offset the zone is at before it, which no
    // later change goes to or from.
    let zone = changes(&[
        ("2026-03-01T00:00:00Z", 3, 1),
        ("2026-06-01T00:00:00Z", 1, 5),
    ]);
    assert_eq!(
        zone.instant(date(2026, 3, 1).at(2, 0, 0, 0)),
        Some(at("2026-02-28T23:00:00Z"))
    );
}

#[test]
fn a_clock_the_changes_pass_over_is_read_in_the_gap_both_of_whose_ends_hold_it_or_is_none() {
    // Changes that do not follow on from each other: the one of the first
    // of May goes from five hours ahead while the zone is two ahead, and
    // the next from one ahead.
    let zone = changes(&[
        ("2026-04-19T22:00:00Z", 2, 2),
        ("2026-05-01T00:00:00Z", 5, 6),
        ("2026-05-01T01:00:00Z", 1, 3),
    ]);
    assert_eq!(
        zone.instant(date(2026, 5, 1).at(2, 30, 0, 0)),
        Some(at("2026-05-01T01:30:00Z"))
    );
    // A change from three hours ahead while the zone is one ahead skips
    // the clocks from one to three, which are of no gap of its own.
    let skipped = changes(&[
        ("2025-01-01T00:00:00Z", 1, 1),
        ("2026-06-01T00:00:00Z", 3, 5),
    ]);
    assert_eq!(skipped.instant(date(2026, 6, 1).at(2, 0, 0, 0)), None);
    // From three on, the clock is in the change's own gap.
    assert_eq!(
        skipped.instant(date(2026, 6, 1).at(3, 0, 0, 0)),
        Some(at("2026-06-01T00:00:00Z"))
    );
    // A clock in the gaps of two changes is read in the first's: an hour
    // and three quarters past midnight, with the offset of none.
    let twice = changes(&[
        ("2026-07-01T00:00:00Z", 0, 2),
        ("2026-07-01T00:30:00Z", 1, 3),
    ]);
    assert_eq!(
        twice.instant(date(2026, 7, 1).at(1, 45, 0, 0)),
        Some(at("2026-07-01T01:45:00Z"))
    );
    // A zone of no changes is UTC.
    assert_eq!(
        changes(&[]).instant(date(2026, 6, 1).at(2, 0, 0, 0)),
        Some(at("2026-06-01T02:00:00Z"))
    );
}

#[test]
fn the_offsets_near_an_instant_are_those_in_force_three_days_either_side() {
    const THREE_DAYS: i64 = 259_200;
    let spring = at("2026-03-29T01:00:00Z").as_second();
    let defined = summer();
    let database = Zone::Database(TimeZone::get("Europe/Amsterdam").unwrap());
    for zone in [&defined, &database] {
        assert_eq!(zone.offsets(spring), (3600, 7200));
        // A change three days on is near, and one a second further is not;
        // one three days back is in force from then on, and the offset
        // before it is not.
        assert_eq!(
            zone.offsets(spring.saturating_sub(THREE_DAYS)),
            (3600, 7200)
        );
        assert_eq!(
            zone.offsets(spring.saturating_sub(THREE_DAYS).saturating_sub(1)),
            (3600, 3600)
        );
        assert_eq!(
            zone.offsets(spring.saturating_add(THREE_DAYS).saturating_sub(1)),
            (3600, 7200)
        );
        assert_eq!(
            zone.offsets(spring.saturating_add(THREE_DAYS)),
            (7200, 7200)
        );
    }
    // Two changes within the days either side are both near: an hour on
    // and back a day later.
    let change = |text: &str, from, to| Transition {
        at: at(text).as_second(),
        from,
        to,
    };
    let twice = Zone::defined(vec![
        change("2025-01-01T00:00:00Z", 3600, 3600),
        change("2026-03-01T00:00:00Z", 3600, 7200),
        change("2026-03-02T00:00:00Z", 7200, 3600),
    ]);
    assert_eq!(
        twice.offsets(at("2026-03-03T00:00:00Z").as_second()),
        (3600, 7200)
    );
    assert_eq!(Zone::Database(TimeZone::UTC).offsets(spring), (0, 0));
    // Past the instants there are, the offset is that at the last.
    let far = Zone::Database(TimeZone::get("America/New_York").unwrap());
    assert_eq!(far.offsets(i64::MAX), (-18_000, -18_000));
    assert_eq!(far.offsets(i64::MIN).0, far.offsets(i64::MIN).1);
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
    let here = zones
        .get("Here", &mut Budget::new())
        .unwrap()
        .unwrap()
        .clone();
    assert_eq!(
        here.instant(date(2026, 1, 1).at(3, 0, 0, 0)),
        Some(at("2026-01-01T00:00:00Z"))
    );
    assert!(matches!(
        zones.get("There", &mut Budget::new()),
        Ok(Some(Zone::Database(_)))
    ));
    assert!(matches!(zones.get("Nowhere", &mut Budget::new()), Ok(None)));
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
        let error = zones.get("Here", &mut Budget::new()).unwrap_err();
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
    let today = lunarlight_calendar::days(2026, 1, 1).unwrap();
    let mut zones = Zones::new(
        calendar.component(),
        &lookup,
        today,
        today.saturating_add(30),
    );
    let here = zones
        .get("Here", &mut Budget::new())
        .unwrap()
        .unwrap()
        .clone();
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
        lunarlight_calendar::days(2004, 1, 1).unwrap(),
        lunarlight_calendar::days(2016, 1, 1).unwrap(),
    );
    let here = zones
        .get("Here", &mut Budget::new())
        .unwrap()
        .unwrap()
        .clone();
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

#[test]
fn a_rule_of_a_zone_ends_at_an_until_in_utc_and_makes_the_change_it_names() {
    // The change of 2009 is on the 29th of March at two, an hour ahead of
    // UTC: at the rule's UNTIL itself, so it is the rule's last.
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:Here\r\nBEGIN:DAYLIGHT\r\n\
                DTSTART:19700329T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\n\
                RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU;UNTIL=20090329T010000Z\r\nEND:DAYLIGHT\r\n\
                BEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nTZOFFSETFROM:+0200\r\n\
                TZOFFSETTO:+0100\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\n\
                END:STANDARD\r\nEND:VTIMEZONE\r\nEND:VCALENDAR\r\n";
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let lookup = |_: &str| None;
    let mut zones = Zones::new(
        calendar.component(),
        &lookup,
        lunarlight_calendar::days(2004, 1, 1).unwrap(),
        lunarlight_calendar::days(2016, 1, 1).unwrap(),
    );
    let here = zones
        .get("Here", &mut Budget::new())
        .unwrap()
        .unwrap()
        .clone();
    for (year, utc) in [
        (2008, "2008-05-31T22:00:00Z"),
        (2009, "2009-05-31T22:00:00Z"),
        (2010, "2010-05-31T23:00:00Z"),
    ] {
        assert_eq!(
            here.instant(date(year, 6, 1).at(0, 0, 0, 0)),
            Some(at(utc)),
            "{year}"
        );
    }
}

#[test]
fn a_wall_clock_in_a_gap_is_read_with_the_offset_from_before_that_gap() {
    // The zone's first change is back from two hours ahead: a gap is read
    // with the offset its own change is from, an hour, and not with the
    // one the first change is from.
    let zone = Zone::defined(vec![
        Transition {
            at: at("2025-10-26T01:00:00Z").as_second(),
            from: 7200,
            to: 3600,
        },
        Transition {
            at: at("2026-03-29T01:00:00Z").as_second(),
            from: 3600,
            to: 7200,
        },
    ]);
    let gap = date(2026, 3, 29).at(2, 30, 0, 0);
    assert_eq!(zone.instant(gap), Some(at("2026-03-29T01:30:00Z")));
}

#[test]
fn a_rule_of_a_zone_makes_the_change_at_an_until_written_as_its_wall_clock() {
    // The change of 2009 is on the 29th of March at two on the clock: at
    // the rule's UNTIL itself, so it is the rule's last.
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:Here\r\nBEGIN:DAYLIGHT\r\n\
                DTSTART:19700329T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\n\
                RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU;UNTIL=20090329T020000\r\nEND:DAYLIGHT\r\n\
                BEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nTZOFFSETFROM:+0200\r\n\
                TZOFFSETTO:+0100\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\n\
                END:STANDARD\r\nEND:VTIMEZONE\r\nEND:VCALENDAR\r\n";
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let lookup = |_: &str| None;
    let mut zones = Zones::new(
        calendar.component(),
        &lookup,
        lunarlight_calendar::days(2004, 1, 1).unwrap(),
        lunarlight_calendar::days(2016, 1, 1).unwrap(),
    );
    let here = zones
        .get("Here", &mut Budget::new())
        .unwrap()
        .unwrap()
        .clone();
    for (year, utc) in [
        (2009, "2009-05-31T22:00:00Z"),
        (2010, "2010-05-31T23:00:00Z"),
    ] {
        assert_eq!(
            here.instant(date(year, 6, 1).at(0, 0, 0, 0)),
            Some(at(utc)),
            "{year}"
        );
    }
}

#[test]
fn each_rdate_of_a_zone_is_a_time_the_expansion_names() {
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:Here\r\nBEGIN:STANDARD\r\n\
                DTSTART:19700101T000000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0000\r\n\
                RDATE:20200101T000000,20240101T000000\r\nEND:STANDARD\r\n\
                BEGIN:DAYLIGHT\r\nDTSTART:19800101T000000\r\nTZOFFSETFROM:+0000\r\n\
                TZOFFSETTO:+0100\r\nRDATE:20220101T000000\r\nEND:DAYLIGHT\r\n\
                END:VTIMEZONE\r\nEND:VCALENDAR\r\n";
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let lookup = |_: &str| None;
    let today = lunarlight_calendar::days(2026, 1, 1).unwrap();
    let read = |budget: &mut Budget| {
        let mut zones = Zones::new(calendar.component(), &lookup, today, today);
        let here = zones.get("Here", budget).unwrap().unwrap().clone();
        (here, zones.cut_short)
    };
    let june = |year| date(year, 6, 1).at(0, 0, 0, 0);
    // With every time it may name, the zone changes in 2020, 2022 and 2024.
    let (whole, cut_short) = read(&mut Budget::new());
    assert!(!cut_short);
    assert_eq!(whole.instant(june(2021)), Some(at("2021-06-01T00:00:00Z")));
    assert_eq!(whole.instant(june(2023)), Some(at("2023-05-31T23:00:00Z")));
    // With one time left, the first RDATE is named and the rest are not.
    let mut budget = Budget::new();
    for _ in 1..MOST_TIMES_OF_AN_EXPANSION {
        assert!(budget.names());
    }
    let (cut, cut_short) = read(&mut budget);
    assert!(cut_short);
    assert_eq!(cut.instant(june(2021)), Some(at("2021-06-01T00:00:00Z")));
    assert_eq!(cut.instant(june(2023)), Some(at("2023-06-01T00:00:00Z")));
    assert!(!budget.names());
}

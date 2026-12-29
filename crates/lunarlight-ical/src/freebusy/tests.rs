use jiff::Timestamp;

use super::*;
use crate::{Calendar, Limits};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn period(kind: BusyType, from: &str, until: &str) -> BusyPeriod {
    BusyPeriod::new(kind, at(from), at(until))
}

/// The free/busy answers `lines` hold, written as one calendar.
fn answers(lines: &str) -> Result<Vec<FreeBusy>, (&'static str, Option<usize>)> {
    let text = format!(
        "BEGIN:VCALENDAR\r\nBEGIN:VFREEBUSY\r\n{lines}\r\nEND:VFREEBUSY\r\nEND:VCALENDAR\r\n"
    );
    Calendar::read(text.as_bytes(), Limits::new())
        .and_then(|calendar| calendar.free_busy())
        .map_err(|error| (error.kind(), error.line()))
}

#[test]
fn an_answer_is_read_into_its_parts() {
    let answers = answers(concat!(
        "UID:a\\, b\r\nDTSTAMP:19970901T100000Z\r\nDTSTART:19971015T050000Z\r\n",
        "DTEND:19971016T050000Z\r\nORGANIZER:mailto:jane@example.com\r\n",
        "FREEBUSY;FBTYPE=FREE:19971015T050000Z/PT8H30M,19971015T160000Z/19971015T170000Z\r\n",
        "FREEBUSY:19971015T050000Z/PT1H\r\nBEGIN:X-NOTE\r\nEND:X-NOTE",
    ))
    .unwrap();
    let answer = &answers[0];
    assert_eq!(answer.uid(), Some("a, b"));
    assert_eq!(answer.stamp(), Some(at("1997-09-01T10:00:00Z")));
    assert_eq!(answer.start(), Some(at("1997-10-15T05:00:00Z")));
    assert_eq!(answer.end(), Some(at("1997-10-16T05:00:00Z")));
    assert_eq!(
        answer.periods(),
        [
            period(
                BusyType::Free,
                "1997-10-15T05:00:00Z",
                "1997-10-15T13:30:00Z"
            ),
            period(
                BusyType::Busy,
                "1997-10-15T05:00:00Z",
                "1997-10-15T06:00:00Z"
            ),
            period(
                BusyType::Free,
                "1997-10-15T16:00:00Z",
                "1997-10-15T17:00:00Z"
            ),
        ]
    );
    assert_eq!(answer.extra()[0].name(), "ORGANIZER");
    assert_eq!(answer.components()[0].name(), "X-NOTE");
    assert_eq!(answer.line(), Some(2));
}

#[test]
fn a_part_that_cannot_be_read_as_its_type_is_kept() {
    let answers = answers("UID:a\r\nUID:b\r\nDTSTAMP:19970901T100000\r\nDTSTAMP:x").unwrap();
    let kept: Vec<&str> = answers[0].extra().iter().map(Property::name).collect();
    assert_eq!(kept, ["UID", "DTSTAMP", "DTSTAMP"]);
    assert_eq!(answers[0].stamp(), None);
    let stamped = self::answers("DTSTAMP:19970901T100000Z\r\nDTSTAMP:19970901T110000Z").unwrap();
    assert_eq!(stamped[0].extra().len(), 1);
}

#[test]
fn a_time_that_is_not_a_moment_in_utc_is_refused_on_its_line() {
    for lines in [
        "DTSTART:19971015T050000",
        "DTSTART;VALUE=DATE:19971015",
        "DTSTART:19971015T050000Z\r\nDTSTART:19971015T050000Z",
        "DTEND;TZID=Europe/Amsterdam:19971015T050000",
        "DTEND:19971015T050000Z\r\nDTEND:19971016T050000Z",
        "FREEBUSY:19971015T050000/PT1H",
        "FREEBUSY:19971015T050000Z/19971015T060000",
        "FREEBUSY:19971015T050000Z/-PT1H",
        "FREEBUSY:19971015T050000Z/19971015T040000Z",
        "FREEBUSY:19971015/PT1H",
        "FREEBUSY:19971015T050000Z",
        "FREEBUSY:",
        "FREEBUSY:99991230T000000Z/P2D",
    ] {
        let line = 3 + lines.matches("\r\n").count();
        assert_eq!(answers(lines), Err(("value", Some(line))), "{lines}");
    }
}

#[test]
fn a_type_it_does_not_know_is_busy_and_a_day_is_24_hours() {
    let answers = answers(
        "FREEBUSY;FBTYPE=X-AWAY:20260328T120000Z/P1D\r\nFREEBUSY;FBTYPE=free:20260328T120000Z/PT0S",
    )
    .unwrap();
    assert_eq!(
        answers[0].periods(),
        [period(
            BusyType::Busy,
            "2026-03-28T12:00:00Z",
            "2026-03-29T12:00:00Z"
        )]
    );
}

#[test]
fn an_answer_is_written_one_line_for_each_type() {
    let answer = FreeBusy::new("fb@example.com", at("2026-12-03T10:00:00Z"))
        .with_start(at("2026-12-24T00:00:00Z"))
        .with_end(at("2026-12-25T00:00:00Z"))
        .with_period(period(
            BusyType::BusyTentative,
            "2026-12-24T12:00:00Z",
            "2026-12-24T13:00:00Z",
        ))
        .with_period(period(
            BusyType::Busy,
            "2026-12-24T10:00:00Z",
            "2026-12-24T11:00:00Z",
        ))
        .with_period(period(
            BusyType::Busy,
            "2026-12-24T09:00:00Z",
            "2026-12-24T10:00:00Z",
        ))
        .with_period(period(
            BusyType::Busy,
            "2026-12-24T14:00:00Z",
            "2026-12-24T15:00:00Z",
        ))
        .with_property(Property::raw("ORGANIZER", "mailto:jane@example.com"))
        .with_component(Component::new("X-NOTE"));
    let written = Calendar::new("p")
        .with_free_busy(&answer)
        .unwrap()
        .write()
        .unwrap();
    assert!(
        written.contains(concat!(
            "BEGIN:VFREEBUSY\r\nUID:fb@example.com\r\nDTSTAMP:20261203T100000Z\r\n",
            "DTSTART:20261224T000000Z\r\nDTEND:20261225T000000Z\r\n",
            "FREEBUSY;FBTYPE=BUSY:20261224T090000Z/20261224T110000Z,20261224T140000Z/202\r\n",
            " 61224T150000Z\r\n",
            "FREEBUSY;FBTYPE=BUSY-TENTATIVE:20261224T120000Z/20261224T130000Z\r\n",
            "ORGANIZER:mailto:jane@example.com\r\nBEGIN:X-NOTE\r\nEND:X-NOTE\r\nEND:VFREEBUSY\r\n",
        )),
        "{written}"
    );
    let read = Calendar::read(written.as_bytes(), Limits::new())
        .unwrap()
        .free_busy()
        .unwrap();
    assert_eq!(read[0].periods(), answer.periods());
    assert_eq!(FreeBusy::default().to_component().unwrap().properties(), []);
}

/// An answer of `count` busy hours, an hour apart.
fn hours(count: usize) -> FreeBusy {
    let stamp = at("2026-12-03T10:00:00Z");
    (0_i64..)
        .step_by(7200)
        .take(count)
        .fold(FreeBusy::new("u", stamp), |answer, offset| {
            let from = stamp.as_second().checked_add(offset).unwrap();
            answer.with_period(BusyPeriod::new(
                BusyType::Busy,
                Timestamp::from_second(from).unwrap(),
                Timestamp::from_second(from.checked_add(3600).unwrap()).unwrap(),
            ))
        })
}

#[test]
fn a_type_of_many_stretches_is_written_as_several_lines_of_a_bounded_number() {
    let most = crate::MOST_VALUES_OF_A_PROPERTY;
    for (count, lines) in [
        (most, vec![most]),
        (most.checked_add(1).unwrap(), vec![most, 1]),
    ] {
        let answer = hours(count);
        let component = answer.to_component().unwrap();
        let listed: Vec<usize> = component
            .find_all("FREEBUSY")
            .map(|property| property.value().split(',').count())
            .collect();
        assert_eq!(listed, lines, "{count}");
        assert_eq!(
            FreeBusy::read(&component).unwrap().periods(),
            answer.periods()
        );
    }
}

#[test]
fn a_time_past_four_digits_of_years_is_refused_when_written() {
    let stamp = at("2026-12-03T10:00:00Z");
    for answer in [
        FreeBusy::new("u", Timestamp::MIN),
        FreeBusy::new("u", stamp).with_start(Timestamp::MIN),
        FreeBusy::new("u", stamp).with_end(Timestamp::MIN),
        FreeBusy::new("u", stamp).with_period(BusyPeriod::new(
            BusyType::Busy,
            Timestamp::MIN,
            stamp,
        )),
    ] {
        assert_eq!(answer.to_component().unwrap_err().kind(), "year");
    }
}

#[test]
fn nothing_an_answer_says_of_someone_is_shown() {
    let answer = FreeBusy::new("secret-uid", Timestamp::UNIX_EPOCH)
        .with_property(Property::raw("ORGANIZER", "mailto:hunter2@example.com"));
    let shown = format!("{answer:?}");
    assert_eq!(
        shown,
        "FreeBusy { start: None, end: None, periods: 0, extra: 1, components: 0, line: None, .. }"
    );
}

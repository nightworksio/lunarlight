use std::sync::Arc;

use super::*;
use crate::{Calendar, Limits};

/// How far past a window the events of `lines` reach, each line list one
/// event.
fn reach(events: &[&[&str]]) -> i64 {
    let mut text = String::from("BEGIN:VCALENDAR\r\n");
    for lines in events {
        for line in [&["BEGIN:VEVENT"], *lines, &["END:VEVENT"]].concat() {
            text.push_str(line);
            text.push_str("\r\n");
        }
    }
    text.push_str("END:VCALENDAR\r\n");
    let calendar = Calendar::read(text.as_bytes(), Limits::new()).unwrap();
    let events: Vec<Arc<Event>> = calendar
        .events()
        .strict()
        .unwrap()
        .into_iter()
        .map(Arc::new)
        .collect();
    past_window(events.iter())
}

#[test]
fn a_zone_is_read_as_far_as_the_longest_time_lasts() {
    let start = "DTSTART;TZID=X:20260320T090000";
    assert_eq!(reach(&[]), 0);
    assert_eq!(reach(&[&[start]]), 0);
    assert_eq!(reach(&[&[start, "DTEND;TZID=X:20260322T100000"]]), 176_400);
    assert_eq!(reach(&[&[start, "DURATION:PT1H"]]), 3_600);
    // The longest of all the events, whichever it is.
    let (hour, minute) = ([start, "DURATION:PT1H"], [start, "DURATION:PT1M"]);
    assert_eq!(reach(&[&hour, &minute]), 3_600);
    assert_eq!(reach(&[&minute, &hour]), 3_600);
    // A length of days may take as much more as two offsets differ by.
    assert_eq!(
        reach(&[&[start, "DURATION:P2D"]]),
        2 * DAY + super::super::MOST_OFFSETS_APART
    );
}

#[test]
fn a_zone_is_read_as_far_as_a_stretch_of_its_own_lasts() {
    let start = "DTSTART;TZID=X:20260320T090000";
    let hour = "DURATION:PT1H";
    for (rdate, seconds) in [
        ("RDATE;TZID=X:20260321T090000", 3_600),
        (
            "RDATE;VALUE=PERIOD;TZID=X:20260321T090000/20260321T110000",
            7_200,
        ),
        ("RDATE;VALUE=PERIOD;TZID=X:20260321T090000/PT3H", 10_800),
        ("RDATE;VALUE=PERIOD;TZID=X:20260321T090000/PT1M", 3_600),
    ] {
        assert_eq!(reach(&[&[start, hour, rdate]]), seconds, "{rdate}");
    }
}

#[test]
fn a_zone_is_read_as_far_as_later_times_are_moved_earlier() {
    let moved = |id: &str, start: &str| {
        reach(&[&[
            &format!("RECURRENCE-ID;{id}"),
            &format!("DTSTART;TZID=X:{start}"),
        ]])
    };
    assert_eq!(
        moved(
            "RANGE=THISANDFUTURE;TZID=X:20260327T090000",
            "20260326T080000"
        ),
        90_000
    );
    assert_eq!(
        moved(
            "RANGE=THISANDFUTURE;TZID=X:20260327T090000",
            "20260328T090000"
        ),
        0
    );
    // One that moves its own time alone is at the time it is moved to.
    assert_eq!(moved("TZID=X:20260327T090000", "20260326T080000"), 0);
}

#[test]
fn a_zone_is_read_no_further_than_a_hundred_years() {
    let start = "DTSTART;TZID=X:20260320T090000";
    assert_eq!(
        reach(&[&[start, "DTEND;TZID=X:99991231T000000"]]),
        MOST_REACH
    );
    assert_eq!(MOST_REACH, 3_155_760_000);
}

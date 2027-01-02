//! `schedule`: each call answered as the bridge answers it, a zone made and
//! freed, and a text that is none, a null zone, or an answer with nowhere to
//! go, refused.

use lunarlight_bridge::schedule as bridge;
use lunarlight_c::schedule::{
    lunarlight_schedule_cron, lunarlight_schedule_fires, lunarlight_schedule_instant,
    lunarlight_schedule_interval, lunarlight_schedule_quiet, lunarlight_schedule_weekly,
    lunarlight_zone_free, lunarlight_zone_tzif,
};

#[cfg(feature = "zones")]
use super::surface::Instant;
use super::surface::called;
use super::surface::schedule::{Zone, cron, interval};
use super::{NOT_UTF8, UNREAD, declined, said, unheld, unplaced};

/// The file of a zone that is UTC under another name: twice the header and
/// its one type of time, and the rule after the last change.
const UTC: &[u8] = b"TZif2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x01\0\0\0\x04\0\0\0\0\0\0UTC\0TZif2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x01\0\0\0\x04\0\0\0\0\0\0UTC\0\nUTC0\n";

#[test]
fn each_call_answers_as_the_bridge_s() {
    let (zone, held) = (Zone::tzif(UTC).unwrap(), bridge::Zone::tzif(UTC).unwrap());
    let firing =
        r#"{ "cron": "0 3 * * *", "after": { "milliseconds": 1767225600000 }, "count": 2 }"#;
    let asked = r#"{ "window": "22:00-07:00", "at": [{ "milliseconds": 1767225600000 }] }"#;
    let days = r#"{ "window": "Sat-Sun", "at": [{ "milliseconds": 1767225600000 }] }"#;
    let placed = r#"{ "wall": "2026-01-01T00:00:00", "gap": "jump" }"#;
    for request in [firing, "{}"] {
        assert_eq!(zone.fires(request), held.fires(request));
    }
    for request in [asked, "{}"] {
        assert_eq!(zone.quiet(request), held.quiet(request));
    }
    for request in [days, "{}"] {
        assert_eq!(zone.weekly(request), held.weekly(request));
    }
    let past = r#"{ "wall": "9999-12-31T23:59:59", "gap": "jump" }"#;
    assert_eq!(zone.instant(past), Ok(None));
    for request in [placed, "{}"] {
        assert_eq!(zone.instant(request), held.instant(request));
    }
    for expression in ["@daily", "0 24 * * *"] {
        assert_eq!(cron(expression), bridge::cron(expression));
    }
    let every = r#"{ "minutes": 90, "after": { "milliseconds": 1767225600000 }, "count": 2 }"#;
    let none = r#"{ "minutes": 0, "after": { "milliseconds": 1767225600000 }, "count": 2 }"#;
    for request in [every, none, "{}"] {
        assert_eq!(interval(request), bridge::interval(request));
    }
    assert_eq!(
        declined(Zone::tzif(b"hush")),
        bridge::Zone::tzif(b"hush").unwrap_err()
    );
}

#[cfg(feature = "zones")]
#[test]
fn a_zone_is_named_as_the_bridge_names_it() {
    use lunarlight_c::schedule::lunarlight_zone_named;

    let placed = r#"{ "wall": "2026-07-01T12:00:00", "gap": "jump" }"#;
    let zone = Zone::named("Europe/Amsterdam").unwrap();
    assert_eq!(
        zone.instant(placed),
        // 2026-07-01T10:00:00Z.
        Ok(Instant::of(1_782_900_000_000).ok())
    );
    assert_eq!(
        declined(Zone::named("Europe/Hush")),
        bridge::Zone::named("Europe/Hush").unwrap_err()
    );
    let unread = declined(called(|out, failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_zone_named(NOT_UTF8.as_ptr(), NOT_UTF8.len(), out, failure) }
    }));
    assert_eq!(said(&unread), UNREAD);
    unplaced(|failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_zone_named(NOT_UTF8.as_ptr(), NOT_UTF8.len(), None, failure) }
    });
}

#[test]
fn a_text_that_is_none_a_null_zone_and_an_answer_with_nowhere_to_go_are_refused() {
    let zone = Zone::tzif(UTC).unwrap();
    let (none, none_len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    for call in [
        lunarlight_schedule_fires,
        lunarlight_schedule_quiet,
        lunarlight_schedule_weekly,
        lunarlight_schedule_instant,
    ] {
        let unread = declined(called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { call(zone.0.lent(), none, none_len, out, failure) }
        }));
        assert_eq!(said(&unread), UNREAD);
        unheld("the zone", |out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { call(None, none, none_len, out, failure) }
        });
        unplaced(|failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { call(None, none, none_len, None, failure) }
        });
    }
    for call in [lunarlight_schedule_cron, lunarlight_schedule_interval] {
        let unread = declined(called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { call(none, none_len, out, failure) }
        }));
        assert_eq!(said(&unread), UNREAD);
        unplaced(|failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { call(none, none_len, None, failure) }
        });
    }
    unplaced(|failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_zone_tzif(none, none_len, None, failure) }
    });
    lunarlight_zone_free(None);
}

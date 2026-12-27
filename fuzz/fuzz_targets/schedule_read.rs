//! Every reader of `lunarlight_schedule` never stops the process, and what
//! it finds holds on every text the fuzzer writes: a text read as a cron
//! expression, as a quiet window and as a weekly one is read or refused
//! with a kind; the
//! instants an expression fires at come one after another, each a minute it
//! names or the instant the clocks jump over one, and those of an interval
//! each a whole number of its minutes from the epoch; and the stretch of a
//! window ends after the instant it was asked about, holding it exactly
//! where the window does, and a weekly window written back within the
//! bound reads as the same window. The zones are POSIX rules whose clocks go forward
//! and back, by an hour and by half of one, so no database is needed.

#![no_main]

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_schedule::{Cron, Interval, MOST_BYTES, Quiet, Schedule, Weekly};

/// Zones whose clocks change in each way: never, by an hour in either
/// hemisphere, and by half an hour.
const ZONES: [&str; 4] = [
    "UTC0",
    "CET-1CEST,M3.5.0,M10.5.0/3",
    "AEST-10AEDT,M10.1.0,M4.1.0/3",
    "<+1030>-10:30<+11>-11,M10.1.0,M4.1.0",
];

/// The seconds from `jiff`'s first instant to its last.
const SPAN: i64 = 253_402_207_200 + 377_705_023_201;

#[derive(Debug, Arbitrary)]
struct Input {
    text: String,
    zone: u8,
    after: i64,
    count: u8,
    minutes: u32,
}

fuzz_target!(|input: Input| {
    let zone = TimeZone::posix(ZONES[usize::from(input.zone) % ZONES.len()]).expect("a POSIX rule");
    let after = Timestamp::from_second(input.after.rem_euclid(SPAN) - 377_705_023_201)
        .expect("an instant jiff holds");
    match Cron::parse(&input.text) {
        Ok(cron) => {
            let schedule = Schedule::new(cron, zone.clone());
            let mut last = after;
            for at in schedule.fires(after).take(usize::from(input.count % 8)) {
                assert!(at > last, "{at} is not after {last}");
                let jumped = at
                    .checked_sub(SignedDuration::from_secs(1))
                    .is_ok_and(|before| zone.to_offset(at) != zone.to_offset(before));
                assert!(cron.names(zone.to_datetime(at)) || jumped, "{at}");
                last = at;
            }
        }
        Err(error) => assert!(!error.kind().is_empty()),
    }
    match Interval::minutes(input.minutes) {
        Ok(interval) => {
            let every = i64::from(input.minutes) * 60;
            let mut last = after;
            for at in interval.fires(after).take(usize::from(input.count % 8)) {
                assert!(at > last, "{at} is not after {last}");
                assert_eq!(at.as_second() % every, 0, "{at}");
                assert!(at.duration_since(last).as_secs() <= every, "{at}");
                last = at;
            }
        }
        Err(error) => assert_eq!(error.kind(), "interval"),
    }
    match Quiet::parse(&input.text, zone.clone()) {
        Ok(window) => {
            if let Some(stretch) = window.stretch(after) {
                assert!(stretch.end() > after && stretch.start() < stretch.end());
                assert_eq!(window.holds(after), stretch.holds(after));
            }
        }
        Err(error) => assert!(!error.kind().is_empty()),
    }
    match Weekly::parse(&input.text, zone.clone()) {
        Ok(window) => {
            if let Some(stretch) = window.stretch(after) {
                assert!(stretch.end() > after && stretch.start() < stretch.end());
                assert_eq!(window.holds(after), stretch.holds(after));
                assert_eq!(window.ends(after).is_some(), stretch.holds(after));
            }
            // A range is written as the days it names from Monday, which
            // may be longer than it was read: past the bound it is refused.
            let written = window.to_string();
            if written.len() <= MOST_BYTES {
                assert_eq!(
                    Weekly::parse(&written, zone).as_ref(),
                    Ok(&window),
                    "{written}"
                );
            }
        }
        Err(error) => assert!(!error.kind().is_empty()),
    }
});

//! A breaker read from any JSON a store holds, and taken through any run
//! of admissions and settlings, never stops the process: one that reads is
//! written as JSON that reads again as itself, every instant it holds is
//! one every language holds, and no trial is let through while another's
//! hold has not run out, unless the breaker closed in between.

#![no_main]

use std::time::Duration;

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_backoff::{
    Admission, AdmissionKind, Backoff, Breaker, MOST_INSTANT_MS, Outcome, Target, Trip,
};

/// Where the runs start: late in 2026, as a clock would say.
const START_MS: i64 = 1_800_000_000_000;

#[derive(Debug, Arbitrary)]
struct Step {
    /// How long after the step before, in milliseconds.
    after: u16,
    /// What happens: an admission, or which outcome settles which request.
    event: u8,
    which: u8,
    named: Option<u32>,
    target: u8,
    draw: Option<u16>,
}

#[derive(Debug, Arbitrary)]
struct Input {
    kept: String,
    failures: u8,
    first_ms: u32,
    longest_ms: u32,
    jitter: bool,
    trial_ms: u32,
    steps: Vec<Step>,
}

fuzz_target!(|input: Input| {
    let read = serde_json::from_str::<Breaker>(&input.kept);
    if let Ok(breaker) = &read {
        let written = serde_json::to_string(breaker).expect("a breaker is written");
        let again: Breaker = serde_json::from_str(&written).expect("it reads again");
        assert_eq!(&again, breaker);
    }
    let mut breaker = read.unwrap_or(Breaker::CLOSED);
    let trip = Trip {
        failures: u32::from(input.failures % 8),
        pause: Backoff {
            first: Duration::from_millis(u64::from(input.first_ms)),
            longest: Duration::from_millis(u64::from(input.longest_ms)),
            jitter: input.jitter,
        },
        trial: Duration::from_millis(u64::from(input.trial_ms)),
    };
    let mut now = START_MS;
    let mut out: Vec<Admission> = Vec::new();
    let mut trials: Vec<Admission> = Vec::new();
    for step in input.steps.iter().take(256) {
        now += i64::from(step.after);
        let at = Timestamp::from_millisecond(now).expect("a time of this century");
        if step.event % 2 == 0 || out.is_empty() {
            let admission = breaker.admit(&trip, at);
            if admission.kind() == AdmissionKind::Trial {
                let held = trials
                    .iter()
                    .find(|trial| trial.until().expect("a trial's hold") > at);
                assert_eq!(held, None, "two trials at {now}: {breaker:?}");
                trials.push(admission);
            }
            if admission.admitted() {
                out.push(admission);
            }
        } else {
            let admission = out.swap_remove(usize::from(step.which) % out.len());
            trials.retain(|trial| *trial != admission);
            let outcome = match step.event / 2 % 5 {
                0 => Outcome::Answered,
                1 => Outcome::Untold,
                2 => Outcome::Throttled(step.named.map(|ms| Duration::from_millis(u64::from(ms)))),
                3 => Outcome::Failed(None),
                _ => Outcome::Failed(Some(Target::hashed(u32::from(step.target % 4)))),
            };
            breaker.settle(&trip, admission, outcome, at, step.draw);
            if breaker.open_until().is_none() {
                trials.clear();
            }
        }
        let kept = serde_json::to_value(breaker).expect("a breaker is written");
        for instant in ["open_until_ms", "trial_until_ms"] {
            if let Some(ms) = kept[instant].as_u64() {
                assert!(ms <= MOST_INSTANT_MS, "{kept}");
            }
        }
    }
});

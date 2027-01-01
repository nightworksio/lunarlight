//! The shared vectors of `vectors/backoff/`, run through this crate.
//!
//! They hold how long a doubling wait is, how far a jittered wait is moved
//! for a given draw, what share of a wait a draw is, what a breaker lets
//! through and becomes over a run of requests, how a kept one is read, how
//! a target is hashed, and what a token bucket lets through and becomes,
//! and how a kept one is read.
//!
//! # The shapes
//!
//! Every wait is in whole milliseconds, and every draw a number from 0 to
//! 65535, two random bytes read big-endian. Each division is rounded down.
//!
//! - `wait/…`: `input` is `{ "first_ms", "longest_ms", "jitter",
//!   "failures", "draw" }`, a backoff and the failures in a row less one,
//!   the draw `null` where none could be made. `expect` is
//!   `{ "ok": { "wait_ms": <n> } }`: `first_ms × 2^failures`, held to the
//!   longer of `longest_ms` and `first_ms`, and where `jitter` is `true`
//!   and there is a draw, `half + half × draw ÷ 65536` with
//!   `half = wait ÷ 2`, at least 1 where the wait is not 0.
//! - `jitter/…`: `input` is `{ "wait_ms", "percent", "draw" }`, a wait,
//!   the share it is moved by and a draw. `expect` is
//!   `{ "ok": { "wait_ms": <n> } }`, the wait moved, or
//!   `{ "error": "out_of_range" }` for a share above 100. With
//!   `spread = wait_ms × percent ÷ 100`, the moved wait is
//!   `wait_ms − spread + 2 × spread × draw ÷ 65536`, held to 2^53 − 1.
//! - `share/…`: `input` is `{ "whole_ms", "draw" }`. `expect` is
//!   `{ "ok": { "wait_ms": <n> } }`, `whole_ms × draw ÷ 65536`.
//!
//! A breaker is written as it is kept, `{ "failures", "trips",
//! "open_until_ms", "trial_until_ms", "target" }`: two counts of 32 bits,
//! two instants in milliseconds since 1970 from 0 to 2^53 − 1 or `null`,
//! and a target's hash of 32 bits or `null`. The last three may be left
//! out, which is `null`. Every instant a case hands it is held to 0 and
//! 2^53 − 1 first.
//!
//! - `breaker/…`: `input` is `{ "trip", "breaker", "steps" }`. `trip` is
//!   `{ "failures", "first_ms", "longest_ms", "jitter", "trial_ms" }`,
//!   when it opens and for how long; `breaker`, where there is one, the
//!   breaker it starts as, and a closed one where it is left out or `null`.
//!   Each step is `{ "at_ms", "event": "admit" }`, a request asked to go,
//!   or `{ "at_ms", "event": "settle", "admission", "outcome", "target",
//!   "after_ms", "draw" }`: what the request let through at the step
//!   numbered `admission`, the first being 0, came to, `outcome` one of
//!   `answered`, `failed`, `throttled` and `untold`; `target`, the text a
//!   failure was about, `after_ms`, the wait a rate limit named, and
//!   `draw`, which moves a jittered pause, each `null` or left out where
//!   there is none. `expect` is `{ "ok": { "steps": [...] } }`, one for each
//!   step: `{ "admission": { "kind", "until_ms" }, "breaker" }` for an
//!   admission, its kind one of `closed`, `trial`, `open` and `trying`
//!   and `until_ms` `null` for `closed`, and `{ "breaker" }` for a
//!   settling, each with the breaker after it.
//! - `kept/…`: `input` is `{ "kept" }`, any JSON. `expect` is
//!   `{ "ok": { "breaker" } }`, the breaker it is as it is written back, or
//!   `{ "error": "unreadable" }` where it is none.
//! - `target/…`: `input` is `{ "name" }`. `expect` is
//!   `{ "ok": { "hash": <n> } }`, the 32-bit FNV-1a hash of its UTF-8.
//!
//! A bucket is written as it is kept, `{ "full_at_ms" }`, the instant it
//! is full again in milliseconds since 1970, from 0 to 2^53 − 1. A rate is
//! `{ "every_ms", "burst" }`, an interval in whole milliseconds and a
//! count of 32 bits.
//!
//! - `bucket/…`: `input` is `{ "rate", "bucket", "steps" }`: `bucket`,
//!   where there is one, the bucket it starts as, and a full one where it
//!   is left out. Each step is `{ "at_ms", "event": "take", "cost" }`, a
//!   cost taken from it, `{ "at_ms", "event": "peek", "cost" }`, the same
//!   asked and not taken, `{ "at_ms", "event": "turn" }`, the next turn
//!   taken whether the bucket holds it or not, or
//!   `{ "event": "give_back", "cost" }`, a cost given back. `expect` is
//!   `{ "ok": { "steps": [...] } }`, one for each step: `{ "taken": {
//!   "admitted", "remaining", "wait_ms", "full_in_ms" }, "bucket" }` for a
//!   take or a peek, `wait_ms` `null` where the cost never goes,
//!   `{ "turn": { "wait_ms" }, "bucket" }` for a turn, and `{ "bucket" }`
//!   for a giving back, each with the bucket after it. With `every = every_ms`, `held = burst`, or
//!   1 where it is 0, `whole = every × held`, `start` the later of the
//!   bucket's instant and `at_ms`, and `next = start + every × cost`, held
//!   to 2^53 − 1: where `every` is 0 the cost goes, `remaining` is `held`
//!   and nothing changes; otherwise the cost goes where `cost ≤ held` and
//!   `next − at_ms ≤ whole`, the bucket then full at `next`, `remaining`
//!   `(whole − (next − at_ms)) ÷ every` and `full_in_ms` `next − at_ms`;
//!   and where it does not, `remaining` is `(whole − (start − at_ms)) ÷
//!   every`, at least 0, `wait_ms` `next − at_ms − whole`, and
//!   `full_in_ms` `start − at_ms`. A turn is a cost of 1 that always
//!   goes: where `every` is 0 it waits 0 and nothing changes, and
//!   otherwise the bucket is full at `next` and the turn waits
//!   `next − at_ms − whole`, at least 0. A giving back moves the instant
//!   back by `every × cost`, to 0 at the earliest.
//! - `kept-bucket/…`: `input` is `{ "kept" }`, any JSON. `expect` is
//!   `{ "ok": { "bucket" } }`, the bucket it is as it is written back, or
//!   `{ "error": "unreadable" }` where it is none.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_backoff::{
        Admission, AdmissionKind, Backoff, Breaker, Bucket, Jitter, Outcome, Rate, Target, Trip,
        share,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Waited {
        first_ms: u64,
        longest_ms: u64,
        jitter: bool,
        failures: u32,
        draw: Option<u16>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Moved {
        wait_ms: u64,
        percent: u8,
        draw: u16,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Shared {
        whole_ms: u64,
        draw: u16,
    }

    fn millis(wait: Duration) -> u64 {
        u64::try_from(wait.as_millis()).unwrap()
    }

    fn wait(input: Json) -> Json {
        let input: Waited = serde_json::from_value(input).unwrap();
        let backoff = Backoff {
            first: Duration::from_millis(input.first_ms),
            longest: Duration::from_millis(input.longest_ms),
            jitter: input.jitter,
        };
        json!({ "ok": { "wait_ms": millis(backoff.wait(input.failures, input.draw)) } })
    }

    fn jitter(input: Json) -> Json {
        let input: Moved = serde_json::from_value(input).unwrap();
        let Some(jitter) = Jitter::percent(input.percent) else {
            return json!({ "error": "out_of_range" });
        };
        let moved = jitter.spread(Duration::from_millis(input.wait_ms), input.draw);
        json!({ "ok": { "wait_ms": millis(moved) } })
    }

    fn shared(input: Json) -> Json {
        let input: Shared = serde_json::from_value(input).unwrap();
        let part = share(Duration::from_millis(input.whole_ms), input.draw);
        json!({ "ok": { "wait_ms": millis(part) } })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Tripped {
        failures: u32,
        first_ms: u64,
        longest_ms: u64,
        jitter: bool,
        trial_ms: u64,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Step {
        at_ms: i64,
        event: String,
        admission: Option<usize>,
        outcome: Option<String>,
        target: Option<String>,
        after_ms: Option<u64>,
        draw: Option<u16>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Stepped {
        trip: Tripped,
        breaker: Option<Breaker>,
        steps: Vec<Step>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Kept {
        kept: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Named {
        name: String,
    }

    fn stepped(input: Json) -> Json {
        let input: Stepped = serde_json::from_value(input).unwrap();
        let trip = Trip {
            failures: input.trip.failures,
            pause: Backoff {
                first: Duration::from_millis(input.trip.first_ms),
                longest: Duration::from_millis(input.trip.longest_ms),
                jitter: input.trip.jitter,
            },
            trial: Duration::from_millis(input.trip.trial_ms),
        };
        let mut breaker = input.breaker.unwrap_or(Breaker::CLOSED);
        let mut admissions: Vec<Option<Admission>> = Vec::new();
        let mut answers = Vec::new();
        for step in input.steps {
            let now = Timestamp::from_millisecond(step.at_ms).unwrap();
            if step.event == "admit" {
                let admission = breaker.admit(&trip, now);
                admissions.push(Some(admission));
                assert_eq!(
                    admission.until_ms().is_none(),
                    admission.kind() == AdmissionKind::Closed
                );
                answers.push(json!({
                    "admission": { "kind": admission.kind().name(), "until_ms": admission.until_ms() },
                    "breaker": breaker,
                }));
                continue;
            }
            assert_eq!(step.event, "settle");
            let admission = admissions[step.admission.unwrap()].unwrap();
            let outcome = match step.outcome.as_deref() {
                Some("answered") => Outcome::Answered,
                Some("failed") => Outcome::Failed(step.target.as_deref().map(Target::of)),
                Some("throttled") => Outcome::Throttled(step.after_ms.map(Duration::from_millis)),
                Some("untold") => Outcome::Untold,
                outcome => panic!("no such outcome: {outcome:?}"),
            };
            breaker.settle(&trip, admission, outcome, now, step.draw);
            admissions.push(None);
            answers.push(json!({ "breaker": breaker }));
        }
        json!({ "ok": { "steps": answers } })
    }

    fn kept(input: Json) -> Json {
        let input: Kept = serde_json::from_value(input).unwrap();
        match serde_json::from_value::<Breaker>(input.kept) {
            Ok(breaker) => json!({ "ok": { "breaker": breaker } }),
            Err(_) => json!({ "error": "unreadable" }),
        }
    }

    fn hashed(input: Json) -> Json {
        let input: Named = serde_json::from_value(input).unwrap();
        json!({ "ok": { "hash": Target::of(&input.name).get() } })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Rated {
        every_ms: u64,
        burst: u32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Taking {
        at_ms: Option<i64>,
        event: String,
        cost: Option<u32>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Filled {
        rate: Rated,
        bucket: Option<Bucket>,
        steps: Vec<Taking>,
    }

    fn filled(input: Json) -> Json {
        let input: Filled = serde_json::from_value(input).unwrap();
        let rate = Rate::every(Duration::from_millis(input.rate.every_ms)).burst(input.rate.burst);
        let mut bucket = input.bucket.unwrap_or(Bucket::FULL);
        let mut answers = Vec::new();
        for step in input.steps {
            if step.event == "give_back" {
                assert_eq!(step.at_ms, None, "a giving back is at no time");
                bucket.give_back(rate, step.cost.unwrap());
                answers.push(json!({ "bucket": bucket }));
                continue;
            }
            let now = Timestamp::from_millisecond(step.at_ms.unwrap()).unwrap();
            if step.event == "turn" {
                assert_eq!(step.cost, None, "a turn is of one request");
                let wait = bucket.turn(rate, now);
                answers.push(json!({ "turn": { "wait_ms": millis(wait) }, "bucket": bucket }));
                continue;
            }
            let cost = step.cost.unwrap();
            let taken = match step.event.as_str() {
                "take" => bucket.take(rate, now, cost),
                "peek" => bucket.peek(rate, now, cost),
                event => panic!("no such event: {event}"),
            };
            answers.push(json!({
                "taken": {
                    "admitted": taken.admitted(),
                    "remaining": taken.remaining(),
                    "wait_ms": taken.wait().map(millis),
                    "full_in_ms": millis(taken.full_in()),
                },
                "bucket": bucket,
            }));
        }
        json!({ "ok": { "steps": answers } })
    }

    fn kept_bucket(input: Json) -> Json {
        let input: Kept = serde_json::from_value(input).unwrap();
        match serde_json::from_value::<Bucket>(input.kept) {
            Ok(bucket) => json!({ "ok": { "bucket": bucket } }),
            Err(_) => json!({ "error": "unreadable" }),
        }
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("bucket") => filled(input),
            Some("kept-bucket") => kept_bucket(input),
            Some("wait") => wait(input),
            Some("jitter") => jitter(input),
            Some("share") => shared(input),
            Some("breaker") => stepped(input),
            Some("kept") => kept(input),
            Some("target") => hashed(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/backoff"),
            "backoff",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}

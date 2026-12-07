//! The shared vectors of `vectors/backoff/`, run through this crate.
//!
//! They hold how long a doubling wait is, how far a jittered wait is moved
//! for a given draw, and what share of a wait a draw is.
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
//!   `half = wait ÷ 2`.
//! - `jitter/…`: `input` is `{ "wait_ms", "percent", "draw" }`, a wait,
//!   the share it is moved by and a draw. `expect` is
//!   `{ "ok": { "wait_ms": <n> } }`, the wait moved, or
//!   `{ "error": "out_of_range" }` for a share above 100. With
//!   `spread = wait_ms × percent ÷ 100`, the moved wait is
//!   `wait_ms − spread + 2 × spread × draw ÷ 65536`.
//! - `share/…`: `input` is `{ "whole_ms", "draw" }`. `expect` is
//!   `{ "ok": { "wait_ms": <n> } }`, `whole_ms × draw ÷ 65536`.

#[cfg(test)]
mod directory {
    //! `vectors/backoff/`, read when the test runs.

    /// Every vector of `vectors/backoff/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/backoff");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_backoff::{Backoff, Jitter, share};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::directory;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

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

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("wait") => wait(input),
            Some("jitter") => jitter(input),
            Some("share") => shared(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "backoff");
            assert_eq!(vector.case, path);
            let answer = answer_case(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}

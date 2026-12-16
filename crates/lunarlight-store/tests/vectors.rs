//! The shared vectors of `vectors/store/`, run through this crate.
//!
//! They hold how a fixed window of an inbound limit counts: a [`Tally`]
//! stepped by [`Tally::take`] under each way a window starts, and the
//! bytes a limiter keeps one as, which an isolate in any language reads.
//! A limit's token bucket is `lunarlight-backoff`'s, held to
//! `vectors/backoff/`.
//!
//! # The shapes
//!
//! A window is `{ "length_ms", "holds", "starts" }`: how long each window
//! is, in milliseconds, how many requests each holds, and where each
//! starts, `aligned`, at a whole multiple of its length since 1970, or
//! `at_first`, at the request that opens it. A tally is
//! `{ "start_ms", "count", "refused" }`, as a limiter keeps it.
//!
//! - `limit/take/…`: `input` is `{ "window", "tally", "steps" }`: the
//!   tally kept before the first step, or `null` for one never written,
//!   and the requests held to it in turn, each `{ "at_ms", "cost" }`.
//!   `expect` is `{ "ok": [<step>] }`, each step
//!   `{ "admitted", "remaining", "wait_ms", "full_in_ms", "first",
//!   "tally" }`: whether the request went, what the window holds after it,
//!   how long until it would go, `null` where it never will, how long until
//!   the window holds all it holds again, whether it is the window's first
//!   refusal, and the tally after it.
//! - `limit/kept/…`: `input` is `{ "tally" }`, answered as `{ "ok": <text> }`,
//!   the bytes it is kept as; or `{ "bytes" }`, answered as
//!   `{ "ok": <tally> }`, the tally they keep, or `{ "error": "unfit" }`
//!   where they keep none.

#![cfg(feature = "limit")]

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_store::{Record, Starts, Tally, Window};
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value as Json, json};

    fn number(given: &Json, key: &str) -> u64 {
        given[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{key} is no whole number"))
    }

    fn instant(ms: u64) -> Timestamp {
        Timestamp::from_millisecond(i64::try_from(ms).unwrap()).unwrap()
    }

    fn window(given: &Json) -> Window {
        let starts = match given["starts"].as_str() {
            Some("aligned") => Starts::Aligned,
            Some("at_first") => Starts::AtFirst,
            other => panic!("no window starts {other:?}"),
        };
        Window::of(Duration::from_millis(number(given, "length_ms")))
            .holds(u32::try_from(number(given, "holds")).unwrap())
            .starting(starts)
    }

    fn tally(given: &Json) -> Tally {
        let count = u32::try_from(number(given, "count")).unwrap();
        let refused = given["refused"].as_bool().unwrap();
        let kept = Tally::new(instant(number(given, "start_ms")), count, refused);
        assert_eq!(kept.start_ms(), number(given, "start_ms"));
        kept
    }

    fn shown(tally: Tally) -> Json {
        json!({ "start_ms": tally.start_ms(), "count": tally.count(), "refused": tally.refused() })
    }

    fn millis(duration: Duration) -> u64 {
        u64::try_from(duration.as_millis()).unwrap()
    }

    fn take(input: &Json) -> Json {
        let window = window(&input["window"]);
        let mut kept = match &input["tally"] {
            Json::Null => Tally::NONE,
            given => tally(given),
        };
        let steps = input["steps"].as_array().unwrap();
        let answers: Vec<Json> = steps
            .iter()
            .map(|step| {
                let now = instant(number(step, "at_ms"));
                let cost = u32::try_from(number(step, "cost")).unwrap();
                let peeked = kept.peek(window, now, cost);
                let counted = kept.take(window, now, cost);
                assert_eq!(peeked, counted, "peek answers as take does");
                json!({
                    "admitted": counted.admitted(),
                    "remaining": counted.remaining(),
                    "wait_ms": counted.wait().map(millis),
                    "full_in_ms": millis(counted.full_in()),
                    "first": counted.first(),
                    "tally": shown(kept),
                })
            })
            .collect();
        json!({ "ok": answers })
    }

    fn kept(input: &Json) -> Json {
        if let Some(given) = input.get("tally") {
            let bytes = tally(given).to_bytes().unwrap();
            return json!({ "ok": String::from_utf8(bytes).unwrap() });
        }
        let bytes = input["bytes"].as_str().unwrap();
        match Tally::from_bytes(bytes.as_bytes()) {
            Ok(read) => json!({ "ok": shown(read) }),
            Err(unfit) => {
                assert!(!format!("{unfit} {unfit:?}").contains(bytes));
                json!({ "error": "unfit" })
            }
        }
    }

    fn answer_case(case: &str, input: &Json) -> Json {
        match case.split('/').take(2).collect::<Vec<_>>()[..] {
            ["limit", "take"] => take(input),
            ["limit", "kept"] => kept(input),
            _ => panic!("{case} is no kind of case store answers"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/store"),
            "store",
            |vector: Vector| {
                let answer = answer_case(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered > 0, "vectors/store holds no case");
    }
}

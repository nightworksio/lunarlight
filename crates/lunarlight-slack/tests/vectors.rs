//! The shared vectors of `vectors/slack/`, run through this crate.
//!
//! They hold what each error code Slack answers with means, and which words
//! are written as a code at all.
//!
//! # The shapes
//!
//! - `refusal/…`: `input` is `{ "code" }`, a code as Slack's answer wrote
//!   it. `expect` is `{ "ok": { "refusal": <name> } }`, what it means:
//!   `token`, `rate_limited`, `gone`, `too_large` or `down`, or `null`
//!   where Slack lists no such code. A code is compared as written, case
//!   included.
//! - `code/…`: `input` is `{ "word" }`. `expect` is
//!   `{ "ok": { "code": <bool> } }`, whether the word is written as Slack
//!   writes an error code: one to 64 bytes, each a lower-case ASCII letter
//!   or `_`.

#[cfg(test)]
mod runner {
    use lunarlight_slack::{Refusal, is_code};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Coded {
        code: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Word {
        word: String,
    }

    fn meant(input: Json) -> Json {
        let input: Coded = serde_json::from_value(input).unwrap();
        json!({ "ok": { "refusal": Refusal::of(&input.code).map(Refusal::name) } })
    }

    fn shaped(input: Json) -> Json {
        let input: Word = serde_json::from_value(input).unwrap();
        json!({ "ok": { "code": is_code(&input.word) } })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("refusal") => meant(input),
            Some("code") => shaped(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/slack"),
            "slack",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}

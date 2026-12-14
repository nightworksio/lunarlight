//! `vectors/problem/`, through the surface's `problem` module.

#![cfg(feature = "problem")]

use crate::surface::problem::{document, explained, folded, retry};
use lunarlight_testkit::vectors::{Vector, answer_vectors};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/problem");

/// The answer the bridge gives the vector of `case`, in the shape of its
/// `expect`: `document/` hands over the problem, `folded/` the list of
/// them, `declared/` the declaration and `retry/` the retry, each as the
/// bridge reads it.
fn answer(case: &str, input: &Value) -> Value {
    let answered = match case.split_once('/').map(|(kind, _)| kind) {
        Some("document") => document(&input["problem"].to_string()),
        Some("folded") => folded(&input["problems"].to_string()),
        Some("declared") => {
            return match explained(&input.to_string()) {
                Ok(explains) => json!({ "ok": explains }),
                Err(failure) => json!({ "error": failure.kind }),
            };
        }
        Some("retry") => retry(&input.to_string()),
        _ => panic!("{case} is no kind of case problem answers"),
    };
    match answered {
        Ok(text) => json!({ "ok": serde_json::from_str::<Value>(&text).unwrap() }),
        Err(failure) => json!({ "error": failure.kind }),
    }
}

#[test]
fn every_problem_vector_is_answered_through_the_bridge() {
    let ran = answer_vectors(VECTORS, "problem", |vector: Vector| {
        let answer = answer(&vector.case, &vector.input);
        (vector.expect, answer)
    })
    .unwrap();
    assert!(ran > 0, "vectors/problem holds no vector");
}

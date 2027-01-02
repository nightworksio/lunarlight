//! `vectors/problem/`, through the surface's `problem` module. The surface
//! takes texts and says no message, so `told/` is marked
//! `PASSED-OVER-BY-BRIDGE.md`.

#![cfg(feature = "problem")]

use crate::surface::problem::{document, explained, folded, retry};
use lunarlight_testkit::vectors::{Vector, answer_vectors_with, carried};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/problem");

/// The answer the bridge gives the vector of `case`, in the shape of its
/// `expect`: `document/` hands over the problem, and answers its document
/// as the exact text too, `folded/` the list of them, `declared/` the
/// declaration and `retry/` the retry, each as the bridge reads it.
fn answer(case: &str, input: &Value) -> Value {
    let answered = match case.split_once('/').map(|(kind, _)| kind) {
        Some("document") => {
            return match document(&input["problem"].to_string()) {
                Ok(text) => {
                    let mut answered: Value = serde_json::from_str(&text).unwrap();
                    answered["text"] = json!(document_text(&text));
                    json!({ "ok": answered })
                }
                Err(failure) => json!({ "error": failure.kind }),
            };
        }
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

/// The document the bridge writes in `answered`, as the exact text it is
/// written as, between `{"document":` and the `,"exit":` after it: read
/// back as a value, it would be written again in another order.
fn document_text(answered: &str) -> &str {
    answered
        .strip_prefix("{\"document\":")
        .and_then(|rest| rest.rsplit_once(",\"exit\":"))
        .map_or("", |(document, _)| document)
}

#[test]
fn every_problem_vector_is_answered_through_the_bridge() {
    let kept: Vec<String> = carried(VECTORS, "BRIDGE")
        .unwrap()
        .into_iter()
        .map(|(case, _)| case)
        .collect();
    let ran = answer_vectors_with(
        VECTORS,
        "problem",
        |case, text| kept.iter().any(|carried| carried == case).then_some(text),
        |vector: Vector| {
            let answer = answer(&vector.case, &vector.input);
            (vector.expect, answer)
        },
    )
    .unwrap();
    assert!(ran > 0, "vectors/problem holds no vector");
}

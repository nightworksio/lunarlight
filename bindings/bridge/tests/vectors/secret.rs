//! The hosts a secret is bound to, `vectors/secret/bound/read/`, through
//! the surface's `secret` module. Of `secret`, the bridge carries the hosts
//! alone (SPEC.md 2.3): a secret's value, its printers and its expiry are
//! each language's own package's, which answer every vector of `secret`.

#![cfg(feature = "secret")]

use crate::surface::secret::listed;
use lunarlight_testkit::vectors::{Vector, answer_vectors_with};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/secret");

/// The hosts `input` lists, as the bridge reads them, or the refusal of
/// the entry that is no host, with the places it names.
fn answer(input: &Value) -> Value {
    match listed(&input["hosts"].to_string()) {
        Ok(hosts) => json!({ "ok": serde_json::from_str::<Value>(&hosts).unwrap() }),
        Err(failure) => json!({
            "error": failure.kind,
            "place": failure.detail["place"],
            "reason": failure.detail["reason"],
            "at": failure.detail["at"],
        }),
    }
}

#[test]
fn every_bound_host_vector_is_answered_through_the_bridge() {
    let ran = answer_vectors_with(
        VECTORS,
        "secret",
        |case, text| case.starts_with("bound/read/").then_some(text),
        |vector: Vector| {
            let answer = answer(&vector.input);
            (vector.expect, answer)
        },
    )
    .unwrap();
    assert!(ran > 0, "vectors/secret holds no bound hosts");
}

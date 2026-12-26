//! `vectors/doctor/`, through the surface's `doctor` module.

#![cfg(feature = "doctor")]

use crate::surface::doctor::Report;
use crate::surface::secret::Secret;
use lunarlight_testkit::vectors::{Vector, answer_vectors, quoted};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/doctor");

/// The most bytes a step's summary takes where a vector leaves `within`
/// out, as `vectors/doctor/` writes it.
const STEP_SUMMARY: usize = 1_048_576;

/// The report `input` holds, as the bridge reads one: each secret of its
/// evidence, `{ "secret": "…", "name": … }` in a vector, made a handle and
/// named by its place among `secrets`.
fn handed(input: &Value, secrets: &mut Vec<Secret>) -> String {
    let mut checks = input["checks"].clone();
    let pieces = checks
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .flat_map(|checked| checked["evidence"].as_array_mut().unwrap().iter_mut())
        .filter_map(|seen| seen["value"].as_array_mut())
        .flatten();
    for piece in pieces {
        if let Some(value) = piece.get("secret").and_then(Value::as_str) {
            let name = piece["name"].as_str();
            secrets.push(Secret::new(value.as_bytes(), name));
            *piece = json!({ "secret": secrets.len() - 1 });
        }
    }
    json!({ "name": input["name"], "checks": checks, "extension": input.get("extension") })
        .to_string()
}

/// The seven renderings of the report `input` describes, each under the key
/// a vector expects it at, as the vectors compare them.
fn answer(input: &Value) -> Value {
    let mut secrets = Vec::new();
    let report = handed(input, &mut secrets);
    let lent: Vec<&Secret> = secrets.iter().collect();
    let report = Report::new(&report, &lent).unwrap();
    let within = input["within"]
        .as_u64()
        .map_or(STEP_SUMMARY, |within| usize::try_from(within).unwrap());
    let (unplaced, root) = (input["unplaced"].as_str(), input["root"].as_str());
    let mut answered = vec![
        ("annotations", quoted(&report.annotations(unplaced))),
        ("code_quality", quoted(&report.code_quality(unplaced))),
        ("github", quoted(&report.github())),
        ("json", quoted(&report.json())),
        ("markdown", quoted(&report.markdown(within))),
        ("sarif", quoted(&report.sarif(unplaced, root))),
        ("text", quoted(&report.text())),
    ];
    answered.sort_unstable();
    json!(answered)
}

#[test]
fn every_doctor_vector_is_answered_through_the_bridge() {
    let ran = answer_vectors(VECTORS, "doctor", |vector: Vector| {
        let expect = vector.expect["ok"].as_object().unwrap();
        let mut expected: Vec<(&str, String)> = expect
            .iter()
            .map(|(key, rendering)| (key.as_str(), quoted(rendering.as_str().unwrap())))
            .collect();
        expected.sort_unstable();
        (json!(expected), answer(&vector.input))
    })
    .unwrap();
    assert!(ran > 0, "vectors/doctor holds no vector");
}

#[test]
fn the_status_and_the_exit_code_are_the_worst_findings() {
    let warned = json!({ "name": "doctor", "checks": [{
        "id": "a", "title": "A", "status": "warn", "what": "w", "means": "m", "todo": "t",
    }] });
    let report = Report::new(&warned.to_string(), &[]).unwrap();
    assert_eq!((report.status(), report.exit_code(3, 4)), ("warn", 3));
}

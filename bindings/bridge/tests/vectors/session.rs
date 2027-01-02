//! `vectors/session/`, through the surface's `session` module: every
//! cookie's id and form token handed as a secret beside the request, as a
//! binding hands them.

#![cfg(feature = "session")]

use crate::surface::secret::Secret;
use crate::surface::session::{check, draw, key, standing};
use crate::time;
use lunarlight_testkit::vectors::{self, Vector};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/session");

/// The answer of a draw, its id, which it names by its place, written as
/// its text: what the vectors expect, where a binding hands it over as a
/// handle.
fn drawn(json: &str, secrets: &[Secret]) -> String {
    let mut answer: Value = serde_json::from_str(json).unwrap();
    let place = answer["id"]["secret"].as_u64().unwrap();
    answer["id"] = json!(text(secrets[usize::try_from(place).unwrap()].expose()));
    answer.to_string()
}

/// The text of `value`, a secret's bytes.
fn text(value: impl AsRef<[u8]>) -> String {
    String::from_utf8(value.as_ref().to_vec()).unwrap()
}

/// A secret `value`, and its place among those a call is handed.
fn lend(value: &str, secrets: &mut Vec<Secret>) -> Value {
    secrets.push(Secret::new(value.as_bytes(), None));
    json!({ "secret": secrets.len() - 1 })
}

/// The session `input` describes, each of its times an instant.
fn judged(input: &Value) -> String {
    let mut judged = input.clone();
    for member in ["created", "seen", "now"] {
        time::placed(&mut judged, member);
    }
    judged.to_string()
}

fn answer(case: &str, input: &Value) -> Value {
    let mut secrets = Vec::new();
    let answer = match case.split('/').next().unwrap() {
        "id" => draw(&vectors::unhex(input["drawn"].as_str().unwrap()).unwrap())
            .map(|answer| drawn(answer.json(), answer.secrets())),
        "key" => {
            let request = match input.get("presented") {
                Some(presented) => {
                    json!({ "presented": lend(presented.as_str().unwrap(), &mut secrets) })
                }
                None => json!({ "written": input["written"] }),
            };
            key(&request.to_string(), &secrets.iter().collect::<Vec<_>>())
        }
        "standing" => standing(&judged(input)).map(|written| {
            let mut answer: Value = serde_json::from_str(&written).unwrap();
            // Past what a double holds apart, the README writes it tagged.
            if let Some(left) = answer["left"].as_u64().filter(|left| *left >= 1 << 53) {
                answer["left"] = json!({ "$integer": left.to_string() });
            }
            answer.to_string()
        }),
        "site" => {
            let mut request = input.clone();
            if let Some(form) = input.get("form") {
                let expected = lend(form["expected"].as_str().unwrap(), &mut secrets);
                let presented = match form["presented"].as_str() {
                    Some(presented) => lend(presented, &mut secrets),
                    None => Value::Null,
                };
                request["form"] = json!({ "expected": expected, "presented": presented });
            }
            check(&request.to_string(), &secrets.iter().collect::<Vec<_>>())
        }
        other => panic!("{other} is no kind of case of session"),
    };
    match answer {
        Ok(written) => json!({ "ok": serde_json::from_str::<Value>(&written).unwrap() }),
        Err(failure) => json!({ "error": failure.kind }),
    }
}

#[test]
fn every_vector_is_answered_as_it_expects() {
    vectors::answer_vectors(VECTORS, "session", |vector: Vector| {
        (vector.expect, answer(&vector.case, &vector.input))
    })
    .unwrap();
}

//! `vectors/schedule/`, through the surface's `schedule` module, each zone
//! by its name in the database the build carries.

#![cfg(feature = "zones")]

use crate::surface::Failure;
use crate::surface::schedule::{Zone, cron, interval};
use crate::time;
use lunarlight_testkit::vectors::{Vector, answer_vectors};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/schedule");

/// What the surface answers, as a vector expects it: a refusal by its kind,
/// and the field it is about where it is about one.
fn told(answer: Result<String, Failure>) -> Value {
    match answer {
        Ok(text) => json!({ "ok": time::told(serde_json::from_str(&text).unwrap()) }),
        Err(failure) => {
            let mut told = failure.detail;
            told.insert("error".to_owned(), json!(failure.kind));
            Value::Object(told)
        }
    }
}

fn answer(case: &str, input: &Value) -> Value {
    if case.starts_with("cron/") {
        return told(cron(input["text"].as_str().unwrap()));
    }
    // What a call is asked is the rest of the input.
    let mut asked = input.clone();
    asked.as_object_mut().unwrap().remove("zone");
    time::placed(&mut asked, "after");
    for at in asked
        .get_mut("at")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        *at = time::json(time::instant(at));
    }
    let asked = asked.to_string();
    if case.starts_with("interval/") {
        return told(interval(&asked));
    }
    let zone = Zone::named(input["zone"].as_str().unwrap()).unwrap();
    match case.split('/').next() {
        Some("fires") => told(zone.fires(&asked)),
        Some("quiet") => told(zone.quiet(&asked)),
        Some("weekly") => told(zone.weekly(&asked)),
        Some("instant") => {
            let at = zone.instant(&asked).unwrap();
            json!({ "ok": at.map(|at| time::told(time::json(at))) })
        }
        _ => panic!("{case}: no such kind of case"),
    }
}

#[test]
fn every_schedule_vector_is_answered_through_the_bridge() {
    let ran = answer_vectors(VECTORS, "schedule", |vector: Vector| {
        let answer = answer(&vector.case, &vector.input);
        (vector.expect, answer)
    })
    .unwrap();
    assert!(ran > 0, "vectors/schedule holds no vector");
}

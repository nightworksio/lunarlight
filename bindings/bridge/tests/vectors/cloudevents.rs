//! `vectors/cloudevents/`, through the surface's `cloudevents` module.

#![cfg(feature = "cloudevents")]

use crate::surface::Failure;
use crate::surface::cloudevents::{each, message, received};
use lunarlight_bridge::cloudevents::{BATCH_JSON, EVENT_JSON};
use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_testkit::vectors::{Vector, answer_vectors};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/cloudevents");

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The bytes the vector holds under `name`, as a text, or under the same
/// name and `_base64`.
fn bytes(input: &Value, name: &str) -> Vec<u8> {
    input[name].as_str().map_or_else(
        || {
            let encoded = input[format!("{name}_base64")].as_str().unwrap();
            decode_base64(encoded).unwrap()
        },
        |text| text.as_bytes().to_vec(),
    )
}

/// What the bridge reads of `body` under `headers`, within the limits the
/// vector sets.
fn read(input: &Value, headers: &Value, body: &[u8]) -> Result<Value, Failure> {
    let limits = input.get("limits").cloned().unwrap_or_else(|| json!({}));
    Ok(json(&received(
        &headers.to_string(),
        body,
        &limits.to_string(),
    )?))
}

/// The events of a document of the media type `media`.
fn document(input: &Value, media: &str) -> Result<Value, Failure> {
    let headers = json!([["content-type", media]]);
    let mut read = read(input, &headers, &bytes(input, "document"))?;
    Ok(read["events"].take())
}

/// What is answered for each event of a batch, as the vectors write it.
fn judged(input: &Value) -> Result<Value, Failure> {
    let limits = input.get("limits").cloned().unwrap_or_else(|| json!({}));
    let mut read = json(&each(&bytes(input, "document"), &limits.to_string())?);
    Ok(read["events"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .map(|event| match event.get_mut("refused") {
            Some(refused) => {
                let mut told = refused["detail"].take();
                told["error"] = refused["kind"].take();
                told
            }
            None => json!({ "ok": event["event"].take() }),
        })
        .collect())
}

/// The headers and the body of a message, as the vectors write them.
fn sent(mode: &str, events: &Value) -> Result<Value, Failure> {
    let mut sent = json(&message(mode, &events.to_string())?);
    let body = decode_base64(sent["body"].as_str().unwrap()).unwrap();
    Ok(match std::str::from_utf8(&body) {
        Ok(text) => json!({ "headers": sent["headers"].take(), "body": text }),
        Err(_) => json!({ "headers": sent["headers"].take(), "body_base64": encode_base64(&body) }),
    })
}

/// The answer the bridge gives the vector of `case`, in the shape of its
/// `expect`.
fn answer(case: &str, input: &Value) -> Value {
    let answered = if case.starts_with("json/read/") {
        document(input, EVENT_JSON).map(|mut events| events[0].take())
    } else if case.starts_with("json/batch/") {
        document(input, BATCH_JSON)
    } else if case.starts_with("json/each/") {
        judged(input)
    } else if case.starts_with("json/write/") {
        sent("structured", &json!([input["event"]])).map(|mut sent| sent["body"].take())
    } else if case.starts_with("http/read/") {
        read(input, &input["headers"], &bytes(input, "body"))
    } else if case.starts_with("http/write/") {
        sent(input["mode"].as_str().unwrap(), &input["events"])
    } else {
        panic!("{case} is no kind of case cloudevents answers");
    };
    match answered {
        Ok(answer) => json!({ "ok": answer }),
        Err(failure) => {
            let mut refused = Value::Object(failure.detail);
            refused["error"] = json!(failure.kind);
            refused
        }
    }
}

#[test]
fn every_cloudevents_vector_is_answered_through_the_bridge() {
    let ran = answer_vectors(VECTORS, "cloudevents", |vector: Vector| {
        let answer = answer(&vector.case, &vector.input);
        (vector.expect, answer)
    })
    .unwrap();
    assert_eq!(ran, 190);
}

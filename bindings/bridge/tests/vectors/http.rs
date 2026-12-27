//! The byte ranges of `vectors/http/`, `range/`, through the surface's
//! `http` module, which carries them alone.

#![cfg(feature = "http")]

use crate::surface::http::{
    answer_range, read_content_range, read_range, received_range, write_range,
};
use lunarlight_testkit::vectors::{Vector, answer_vectors_with};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/http");

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// A `Range` read, and written again from the ranges it was read as.
fn read(field: &str) -> Value {
    match read_range(field) {
        Ok(read) => {
            let read = json(&read);
            // A suffix of no bytes is read, as a server may be sent one, and
            // never written, as it asks for nothing.
            if field != "bytes=-0" {
                let again = write_range(&read["ranges"].to_string());
                assert_eq!(again.as_deref(), Ok(read["written"].as_str().unwrap()));
            }
            json!({ "ok": read })
        }
        Err(failure) => json!({ "error": failure.kind, "at": failure.detail["at"] }),
    }
}

fn answer(case: &str, input: &Value) -> Value {
    let field = || input["field"].as_str().unwrap();
    match case.split('/').nth(1) {
        Some("read") => read(field()),
        Some("content") => match read_content_range(field()) {
            Ok(read) => json!({ "ok": json(&read) }),
            Err(failure) => json!({ "error": failure.kind, "at": failure.detail["at"] }),
        },
        Some("answer") => json!({ "ok": json(&answer_range(&input.to_string()).unwrap()) }),
        Some("received") => {
            let mut given = input.clone();
            if let Some(asked) = input["asked"].as_str() {
                given["asked"] = json!(format!("bytes={asked}"));
            }
            match received_range(&given.to_string()) {
                Ok(received) => json!({ "ok": json(&received) }),
                Err(failure) => json!({ "error": failure.kind }),
            }
        }
        _ => panic!("{case}: no such kind of case"),
    }
}

#[test]
fn every_range_vector_is_answered_through_the_bridge() {
    let ran = answer_vectors_with(
        VECTORS,
        "http",
        |case, text| case.starts_with("range/").then_some(text),
        |vector: Vector| {
            let answer = answer(&vector.case, &vector.input);
            (vector.expect, answer)
        },
    )
    .unwrap();
    assert!(ran > 0, "vectors/http holds no range");
}

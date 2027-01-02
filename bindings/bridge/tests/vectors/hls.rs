//! `vectors/hls/`, through the surface's `hls` module.

#![cfg(feature = "hls")]

use crate::surface::Failure;
use crate::surface::hls::{every, read, rewrite, rewrite_every, value};
use crate::surface::secret::Secret;
use lunarlight_encoding::decode_base64;
use lunarlight_testkit::vectors::{Vector, answer_vectors};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/hls");

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// What the surface answers, as a vector expects it.
fn told(answer: Result<Value, Failure>) -> Value {
    match answer {
        Ok(answer) => json!({ "ok": answer }),
        Err(failure) => json!({ "error": failure.kind }),
    }
}

/// The bytes of the playlist of `input`.
fn playlist(input: &Value) -> Vec<u8> {
    match input["playlist"].as_str() {
        Some(text) => text.as_bytes().to_vec(),
        None => decode_base64(input["playlist_base64"].as_str().unwrap()).unwrap(),
    }
}

/// What `input` is read with, its address lent as a secret whole.
fn options(input: &Value) -> (String, Vec<Secret>) {
    let mut options = json!({});
    for name in ["imported", "limits"] {
        if let Some(given) = input.get(name) {
            options[name] = given.clone();
        }
    }
    let mut secrets = Vec::new();
    if let Some(address) = input["address"].as_str() {
        secrets.push(Secret::new(address.as_bytes(), None));
        options["address"] = json!([{ "secret": 0 }]);
    }
    (options.to_string(), secrets)
}

/// `input` rewritten, each address `replace` names replaced, and read back:
/// every address is where it was, and is the one it was replaced with.
fn rewritten(case: &str, input: &Value) -> Result<Value, Failure> {
    let bytes = playlist(input);
    let (options, secrets) = options(input);
    let lent: Vec<&Secret> = secrets.iter().collect();
    let before = json(&read(&bytes, &options, &lent)?);
    let before = before["addresses"].as_array().unwrap();
    let new = |address: &Value| input["replace"].get(address["reference"].as_str().unwrap());
    let replace: Vec<Option<&Value>> = before.iter().map(new).collect();
    let written = rewrite(&bytes, &options, &json!(replace).to_string(), &lent)?;
    let after = json(&read(written.as_bytes(), &options, &lent).unwrap());
    let after = after["addresses"].as_array().unwrap();
    assert_eq!(after.len(), before.len(), "{case}");
    for (before, after) in before.iter().zip(after) {
        let wanted = new(before).unwrap_or(&before["written"]);
        assert_eq!(&after["written"], wanted, "{case}");
        assert_eq!(after["role"], before["role"], "{case}");
    }
    Ok(json!(written))
}

/// Every address of `input`, and its text with each `replace` names
/// replaced.
fn replaced(input: &Value) -> Result<Value, Failure> {
    let bytes = playlist(input);
    let (options, secrets) = options(input);
    let lent: Vec<&Secret> = secrets.iter().collect();
    let addresses = json(&every(&bytes, &options, &lent)?);
    let found = addresses.as_array().unwrap().iter();
    let replace: Vec<Option<&Value>> = found
        .map(|address| input["replace"].get(address["reference"].as_str().unwrap()))
        .collect();
    let written = rewrite_every(&bytes, &options, &json!(replace).to_string(), &lent)?;
    Ok(json!({ "addresses": addresses, "written": written }))
}

fn answer(case: &str, input: &Value) -> Value {
    match case.split('/').next() {
        Some("read") => {
            let (options, secrets) = options(input);
            let lent: Vec<&Secret> = secrets.iter().collect();
            told(read(&playlist(input), &options, &lent).map(|read| json(&read)))
        }
        Some("rewrite") => told(rewritten(case, input)),
        Some("every") => told(replaced(input)),
        Some("value") => json!({ "ok": json(&value(input["value"].as_str().unwrap())) }),
        _ => panic!("{case}: no such kind of case"),
    }
}

#[test]
fn every_hls_vector_is_answered_through_the_bridge() {
    let ran = answer_vectors(VECTORS, "hls", |vector: Vector| {
        let answer = answer(&vector.case, &vector.input);
        (vector.expect, answer)
    })
    .unwrap();
    assert!(ran > 0, "vectors/hls holds no vector");
}

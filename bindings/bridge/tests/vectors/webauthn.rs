//! `vectors/webauthn/`, through the surface's `webauthn` module.
//!
//! The bridge carries the passkey ceremonies, so every case of
//! `configuration/`, `registration-options/`, `authentication-options/`,
//! `registration/`, `authentication/`, `record/` and `ceremony/` is
//! answered through it. Apple's App Attest, Android's key attestation, the
//! metadata service and the models are not carried, and a package checks
//! them with its own code: their directories are marked
//! `PASSED-OVER-BY-BRIDGE.md`. Every case
//! is answered as the crate's own runner answers it, the bridge's `now`
//! an instant and its bytes as lists.

#![cfg(feature = "webauthn")]

use crate::surface::webauthn::{
    begin_authentication, begin_registration, ceremony, configuration, finish_authentication,
    finish_registration, record,
};
use crate::surface::{Failure, Instant};
use crate::time;
use lunarlight_testkit::vectors::{answer_every, carried, hex, unhex};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/webauthn");

/// `input` with `now`, in seconds, as the bridge reads it, an instant.
fn at_an_instant(input: &Value) -> Value {
    let mut asked = input.clone();
    let now = Instant::of(input["now"].as_i64().unwrap() * 1000).unwrap();
    asked["now"] = time::json(now);
    asked
}

/// The bytes the base64url `text` writes, as a list.
fn bytes(text: &Value) -> Value {
    json!(lunarlight_encoding::decode_base64url(text.as_str().unwrap()).unwrap())
}

/// `extensions`, a list of bytes or `null`, in hex as the vectors write them.
fn extensions(answer: &mut Value) {
    let listed = answer["extensions"].take();
    answer["extensions"] = match listed.as_array() {
        None => Value::Null,
        Some(listed) => {
            let bytes: Vec<u8> = listed
                .iter()
                .map(|byte| u8::try_from(byte.as_u64().unwrap()).unwrap())
                .collect();
            json!(hex(&bytes))
        }
    };
}

/// A ceremony begun, its options read as JSON, as the vectors compare them.
fn begun(answer: &str) -> Value {
    let mut begun: Value = serde_json::from_str(answer).unwrap();
    let options: Value = serde_json::from_str(begun["options"].as_str().unwrap()).unwrap();
    begun["options"] = options;
    begun
}

/// What the bridge answers for the case `case` of `input`.
fn answer(case: &str, input: &Value) -> Result<Value, Failure> {
    let text = |name: &str| input[name].as_str().unwrap().to_owned();
    match case.split('/').next().unwrap() {
        "configuration" => configuration(&text("configuration")).map(|()| json!(true)),
        "registration-options" => {
            let mut asked = at_an_instant(input);
            asked["user"]["id"] = bytes(&input["user"]["id"]);
            asked.as_object_mut().unwrap().remove("drawn");
            let random = unhex(&text("drawn")).unwrap();
            begin_registration(&asked.to_string(), &random).map(|answer| begun(&answer))
        }
        "authentication-options" => {
            let mut asked = at_an_instant(input);
            asked.as_object_mut().unwrap().remove("drawn");
            let random = unhex(&text("drawn")).unwrap();
            begin_authentication(&asked.to_string(), &random).map(|answer| begun(&answer))
        }
        "registration" => finish_registration(&at_an_instant(input).to_string()).map(|answer| {
            let mut answer: Value = serde_json::from_str(&answer).unwrap();
            extensions(&mut answer);
            answer
        }),
        "authentication" => {
            finish_authentication(&at_an_instant(input).to_string()).map(|answer| {
                let mut answer: Value = serde_json::from_str(&answer).unwrap();
                extensions(&mut answer);
                answer
            })
        }
        "record" => record(&text("record")).map(|written| json!(written)),
        "ceremony" => ceremony(&text("ceremony")).map(|written| json!(written)),
        other => panic!("{other} is no kind of case of webauthn"),
    }
}

#[test]
fn every_passkey_vector_is_answered_through_the_bridge() {
    let kept = carried(VECTORS, "BRIDGE").unwrap();
    let vectors = kept
        .iter()
        .map(|(case, text)| (case.as_str(), (case.as_str(), text.as_str())));
    let ran = answer_every(vectors, |(case, text)| {
        let mut vector: Value = serde_json::from_str(text).unwrap();
        let answered = match answer(case, &vector["input"]) {
            Ok(answer) => json!({ "ok": answer }),
            Err(failure) => json!({ "error": failure.kind }),
        };
        (vector["expect"].take(), answered)
    })
    .unwrap();
    assert!(ran > 100, "vectors/webauthn holds {ran} passkey vectors");
}

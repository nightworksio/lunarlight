//! `vectors/webauthn/`, through the surface's `webauthn` module.
//!
//! The bridge carries the passkey ceremonies, so every case of
//! `configuration/`, `registration-options/`, `authentication-options/`,
//! `registration/`, `authentication/`, `record/` and `ceremony/` is
//! answered through it. The cases of `app-attest/` and `android-attest/`
//! are passed over: Apple's App Attest and Android's key attestation are
//! not carried, and a package checks them with its own code. Every case
//! is answered as the crate's own runner answers it, the bridge's `now`
//! in milliseconds and its bytes as lists.

#![cfg(feature = "webauthn")]

use crate::surface::Failure;
use crate::surface::webauthn::{
    begin_authentication, begin_registration, ceremony, configuration, finish_authentication,
    finish_registration, record,
};
use lunarlight_testkit::vectors::{answer_every, files, hex, unhex};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/webauthn");

/// The parts of the vectors the bridge does not carry.
const PASSED_OVER: [&str; 2] = ["app-attest/", "android-attest/"];

/// `input` with `now`, in seconds, as the bridge reads it, in milliseconds.
fn at_milliseconds(input: &Value) -> Value {
    let mut asked = input.clone();
    asked["now"] = json!(input["now"].as_i64().unwrap() * 1000);
    asked
}

/// The bytes the base64url `text` writes, as a list.
fn bytes(text: &Value) -> Value {
    use base64::Engine as _;
    let engine = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    json!(engine.decode(text.as_str().unwrap()).unwrap())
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
            let mut asked = at_milliseconds(input);
            asked["user"]["id"] = bytes(&input["user"]["id"]);
            asked.as_object_mut().unwrap().remove("drawn");
            let random = unhex(&text("drawn")).unwrap();
            begin_registration(&asked.to_string(), &random).map(|answer| begun(&answer))
        }
        "authentication-options" => {
            let mut asked = at_milliseconds(input);
            asked.as_object_mut().unwrap().remove("drawn");
            let random = unhex(&text("drawn")).unwrap();
            begin_authentication(&asked.to_string(), &random).map(|answer| begun(&answer))
        }
        "registration" => finish_registration(&at_milliseconds(input).to_string()).map(|answer| {
            let mut answer: Value = serde_json::from_str(&answer).unwrap();
            extensions(&mut answer);
            answer
        }),
        "authentication" => {
            finish_authentication(&at_milliseconds(input).to_string()).map(|answer| {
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
    let files = files(VECTORS).unwrap();
    let vectors = files.iter().filter_map(|(path, text)| {
        let case = path.strip_suffix(".json")?;
        let passed = PASSED_OVER.iter().any(|part| case.starts_with(part));
        (!passed).then_some((case, (case, text.as_slice())))
    });
    let ran = answer_every(vectors, |(case, text)| {
        let mut vector: Value = serde_json::from_slice(text).unwrap();
        let answered = match answer(case, &vector["input"]) {
            Ok(answer) => json!({ "ok": answer }),
            Err(failure) => json!({ "error": failure.kind }),
        };
        (vector["expect"].take(), answered)
    })
    .unwrap();
    assert!(ran > 100, "vectors/webauthn holds {ran} passkey vectors");
}

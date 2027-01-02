//! `vectors/openid/`, through the surface's `openid` module.
//!
//! A token is checked as a binding hands it over: the request as JSON, the
//! token and what was issued with it, its nonce, its access token and its
//! code, each lent as a secret handle whose place the request names. A
//! token whose vector says `screen` is screened first, with no keys, and
//! refused by the screen where it would be.

#![cfg(feature = "openid")]

use crate::surface::Failure;
use crate::surface::openid::{IdToken, check, screen};
use crate::surface::secret::Secret;
use crate::time;
use lunarlight_testkit::vectors::answer_every;
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/openid");

/// What a request names by the place of a secret handle.
const LENT: [&str; 4] = ["token", "nonce", "access_token", "code"];

/// The token `input` presents, checked against the rules it states,
/// screened first where it says `screen`.
fn answer(input: &Value) -> Result<IdToken, Failure> {
    let mut presented = input.clone();
    let mut secrets = Vec::new();
    for field in LENT {
        if let Some(value) = presented.get(field).and_then(Value::as_str) {
            secrets.push(Secret::new(value.as_bytes(), None));
            presented[field] = json!(secrets.len() - 1);
        }
    }
    time::placed(&mut presented, "now");
    let handles: Vec<&Secret> = secrets.iter().collect();
    let fields = presented.as_object_mut().unwrap();
    if fields.remove("screen") == Some(json!(true)) {
        let mut keyless = fields.clone();
        keyless.remove("jwks");
        screen(&Value::Object(keyless).to_string(), &handles)?;
    }
    check(&presented.to_string(), &handles)
}

#[test]
fn every_openid_vector_is_answered_through_the_bridge() {
    let vectors = lunarlight_testkit::vectors::read(VECTORS).unwrap();
    let ran = answer_every(vectors, |text| {
        let mut vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
        let answer = match answer(&vector["input"]) {
            Ok(token) => json!({ "ok": { "id": token.id() } }),
            Err(failure) => match failure.detail.get("timing") {
                Some(timing) => json!({ "error": failure.kind, "timing": timing }),
                None => json!({ "error": failure.kind }),
            },
        };
        (vector["expect"].take(), answer)
    })
    .unwrap();
    assert!(ran > 0, "vectors/openid holds no vector");
}

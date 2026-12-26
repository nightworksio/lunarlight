//! `lunarlight_aws::secrets::SecretValue::read` and its `values`,
//! `lunarlight_aws::s3::listed`, and
//! `lunarlight_aws::lambda::RequestPayload::read` and `lambda::response`,
//! read and write any bytes without stopping the process, and show no
//! secret they read.
//!
//! The first byte picks what the rest is read as, and the status it is
//! answered with: an answer of Secrets Manager, the listing of a bucket's
//! keys, an event of Lambda, or the body of a response a function answers
//! with.
//!
//! A secret's value is shown by neither its `Debug` nor the `Debug` of the
//! values it holds, and only a refusal quotes what was said. A request read
//! from an event is written again as an event that reads as the same
//! request, and writing that one gives the same text. A response's body
//! reads back from what is written, in base64 or as text. A listing goes on
//! after the last name it gives, and a refusal of one holds none.

#![no_main]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use libfuzzer_sys::fuzz_target;
use lunarlight_aws::lambda::{self, RequestPayload};
use lunarlight_aws::s3;
use lunarlight_aws::secrets::SecretValue;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::SecretText;

/// The statuses the first byte picks from.
const STATUSES: [u16; 6] = [200, 204, 400, 403, 500, 503];

/// The shortest secret whose absence from a `Debug` is checked: a shorter
/// one is a word the `Debug` may hold by right.
const CHECKED: usize = 12;

fuzz_target!(|data: &[u8]| {
    let Some((first, rest)) = data.split_first() else {
        return;
    };
    let status = STATUSES[usize::from(first >> 2) % STATUSES.len()];
    match first % 4 {
        0 => secrets(status, rest),
        1 => event(rest),
        2 => listing(status, rest),
        _ => answered(status, rest),
    }
});

fn secrets(status: u16, body: &[u8]) {
    match SecretValue::read(Response::new(status, Headers::new(), body)) {
        Ok(value) => {
            assert!((200..300).contains(&status));
            let shown = format!("{value:?}");
            if let Some(text) = value.text() {
                let text = text.expose();
                assert!(
                    text.len() < CHECKED || !shown.contains(text.as_str()),
                    "{shown}"
                );
            }
            let Ok(values) = value.values() else {
                return;
            };
            let mut shown = format!("{values:?}");
            for (name, held) in &values {
                assert_eq!(held.name(), Some(name.as_str()));
                shown = shown.replace(&format!("{name:?}"), " ");
                shown = shown.replace(&format!("[REDACTED:{name}]"), " ");
            }
            for held in values.values() {
                let held = held.expose();
                assert!(
                    held.len() < CHECKED || !shown.contains(held.as_str()),
                    "{shown}"
                );
            }
        }
        Err(error) => {
            assert_eq!(error.status().is_some(), error.kind() == "refused");
            assert!(error.said().is_none() || error.kind() == "refused");
            let _ = error.to_string();
        }
    }
}

fn listing(status: u16, body: &[u8]) {
    match s3::listed(&Response::new(status, Headers::new(), body)) {
        Ok(listed) => {
            assert!((200..300).contains(&status));
            let last = listed.keys().last().max(listed.prefixes().last());
            assert!(
                listed
                    .more()
                    .is_none_or(|more| last.is_some_and(|last| last == more))
            );
        }
        Err(error) => {
            assert!(!error.kind().is_empty());
            let _ = (error.to_string(), format!("{error:?}"));
        }
    }
}

fn event(bytes: &[u8]) {
    let Ok(request) = RequestPayload::read(bytes) else {
        return;
    };
    let written = request.written();
    let again = RequestPayload::read(written.expose().as_bytes())
        .unwrap_or_else(|error| panic!("{error}: {written}"));
    assert_eq!(again, request);
    assert_eq!(again.written(), written);
    let _ = request.target();
    let _ = format!("{request:?}");
}

fn answered(status: u16, body: &[u8]) {
    let mut headers = Headers::new();
    headers.add("Set-Cookie", SecretText::plain("session=1"));
    headers.add(
        "content-type",
        SecretText::plain("application/octet-stream"),
    );
    let response = Response::new(status, headers, body);
    let written = lambda::response(&response).unwrap();
    let json: serde_json::Value = serde_json::from_str(&written.expose()).unwrap();
    assert_eq!(json["statusCode"], serde_json::json!(status));
    assert_eq!(json["cookies"], serde_json::json!(["session=1"]));
    let text = json["body"].as_str().unwrap();
    let read = if json["isBase64Encoded"] == serde_json::json!(true) {
        STANDARD.decode(text).unwrap()
    } else {
        text.as_bytes().to_vec()
    };
    assert_eq!(read, body);
}

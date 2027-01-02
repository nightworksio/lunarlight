//! The instants the vectors write in RFC 3339, as a binding hands them over.

#![cfg(any(
    feature = "openid",
    feature = "redact",
    feature = "schedule",
    feature = "session",
    feature = "token",
    feature = "trace",
    feature = "webauthn",
    feature = "webhook"
))]

use jiff::Timestamp;
use serde_json::{Value, json};

use crate::surface::Instant;

/// The instant `text` writes, cut down to the millisecond, as a host cuts the
/// time it asks at.
pub(crate) fn instant(text: &Value) -> Instant {
    let at: Timestamp = text.as_str().unwrap().parse().unwrap();
    let milliseconds = at.as_nanosecond().div_euclid(1_000_000);
    Instant::of(i64::try_from(milliseconds).unwrap()).unwrap()
}

/// `instant`, as JSON hands one over.
pub(crate) fn json(instant: Instant) -> Value {
    json!({ "milliseconds": instant.milliseconds() })
}

/// The member `name` of `given`, where it has one, an instant as JSON hands
/// one over, in place of the text the vector writes.
pub(crate) fn placed(given: &mut Value, name: &str) {
    if let Some(text) = given.get_mut(name) {
        *text = json(instant(text));
    }
}

/// `answer`, each instant it holds written as the vectors write one: to the
/// second, in UTC.
pub(crate) fn told(answer: Value) -> Value {
    match answer {
        Value::Object(members) => match members.get("milliseconds").and_then(Value::as_i64) {
            Some(milliseconds) if members.len() == 1 => {
                json!(
                    Timestamp::from_millisecond(milliseconds)
                        .unwrap()
                        .to_string()
                )
            }
            _ => members
                .into_iter()
                .map(|(name, member)| (name, told(member)))
                .collect(),
        },
        Value::Array(items) => items.into_iter().map(told).collect(),
        other => other,
    }
}

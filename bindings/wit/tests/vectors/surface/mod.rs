//! The bridge's surface, over the component.

#![allow(dead_code, reason = "a runner names the part of the surface it calls")]

/// Has a `$failure` of the world's, whose kind says all it is about, be a
/// failure of the bridge's.
macro_rules! refused {
    ($failure:path) => {
        impl From<$failure> for super::Failure {
            fn from(failure: $failure) -> Self {
                super::failed(&failure.kind, failure.message, |_| serde_json::Value::Null)
            }
        }
    };
}

pub mod cassette;
pub mod cloudevents;
pub mod doctor;
pub mod egress;
pub mod hls;
pub mod http;
pub mod locale;
pub mod messageformat;
pub mod openid;
pub mod problem;
pub mod redact;
pub mod schedule;
pub mod secret;
pub mod session;
pub mod statement;
pub mod token;
pub mod trace;
pub mod webauthn;
pub mod webhook;

use std::cell::RefCell;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::caller::nightworksio::lunarlight::secret::Secret as Handle;
use crate::caller::nightworksio::lunarlight::time;

pub use lunarlight_bridge::{Failure, Instant};

/// `instant`, as the world has one.
pub fn handed(instant: Instant) -> time::Instant {
    time::Instant {
        milliseconds: instant.milliseconds(),
    }
}

thread_local! {
    /// The handles the JSON being read names by their place, or those of the
    /// answer being written.
    static PLACED: RefCell<Vec<&'static Handle>> = const { RefCell::new(Vec::new()) };
}

/// A secret the JSON names is the handle at its place.
impl<'de> Deserialize<'de> for &Handle {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let place = usize::deserialize(deserializer)?;
        PLACED
            .with_borrow(|placed| placed.get(place).copied())
            .ok_or_else(|| serde::de::Error::custom("no secret is there"))
    }
}

/// A secret the component answers is written as the place its value has
/// among those handed over.
impl Serialize for Handle {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let place = PLACED.with_borrow(|placed| {
            let same = |held: &&&Handle| held.expose() == self.expose();
            placed.iter().take_while(|held| !same(held)).count()
        });
        place.serialize(serializer)
    }
}

/// No JSON a runner writes holds a secret the component made.
impl<'de> Deserialize<'de> for Handle {
    fn deserialize<D: Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        Err(serde::de::Error::custom(
            "a secret is made by the component",
        ))
    }
}

/// The value of the world's types `json` writes, each secret it names the
/// one at its place in `secrets`; none where no value of theirs says it.
pub fn typed<T: DeserializeOwned>(json: &str, secrets: &[&secret::Secret]) -> Option<T> {
    PLACED.set(secrets.iter().map(|secret| secret.handle).collect());
    let mut reader = serde_json::Deserializer::from_str(json);
    reader.disable_recursion_limit();
    T::deserialize(&mut reader).ok()
}

/// The same, and none where `json` has a field the type has not, which serde
/// passes over and the bridge refuses.
pub fn whole<T: DeserializeOwned + Serialize>(
    json: &str,
    secrets: &[&secret::Secret],
) -> Option<T> {
    let value: T = typed(json, secrets)?;
    let said = serde_json::to_value(&value).unwrap();
    let given: Value = serde_json::from_str(json).unwrap();
    let fields = given.as_object()?;
    fields
        .iter()
        .all(|(name, field)| field.is_null() || said.get(name).is_some())
        .then_some(value)
}

/// `value` without the fields that hold nothing, which the bridge leaves out
/// of some of its answers.
pub fn lean(value: Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .into_iter()
            .filter(|(_, field)| !field.is_null())
            .map(|(name, field)| (name, lean(field)))
            .collect(),
        Value::Array(items) => items.into_iter().map(lean).collect(),
        other => other,
    }
}

/// What the component answered, as the JSON the bridge writes of it, a
/// secret in it named by its place in `secrets`.
pub fn written_with(answer: &impl Serialize, secrets: &[&secret::Secret]) -> String {
    PLACED.set(secrets.iter().map(|secret| secret.handle).collect());
    serde_json::to_string(answer).unwrap()
}

/// What the component answered, as the JSON the bridge writes of it.
pub fn written(answer: &impl Serialize) -> String {
    written_with(answer, &[])
}

/// The failure of `kind`, a case of a variant of the world's, whose value the
/// bridge has as `detail` has it.
pub fn failed(
    kind: &impl Serialize,
    message: String,
    detail: impl FnOnce(Value) -> Value,
) -> Failure {
    let (name, about) = match serde_json::to_value(kind).unwrap() {
        Value::String(name) => (name, Value::Null),
        Value::Object(case) => case.into_iter().next().unwrap(),
        other => panic!("{other} is no case"),
    };
    // A kind the world has no case for is one it was not told of.
    assert_ne!(name, "other", "{about} is a kind of failure with no case");
    let detail = match detail(about) {
        Value::Object(fields) => fields
            .into_iter()
            .filter(|(_, field)| !field.is_null())
            .collect(),
        _ => Map::new(),
    };
    Failure {
        detail,
        ..Failure::new(name.leak(), message)
    }
}

/// The failure of `kind` of a token or a delivery, which says which of its
/// times is not accepted or what else it is about.
pub fn refused(kind: &impl Serialize, message: String) -> Failure {
    let timed = serde_json::to_value(kind).unwrap();
    let timed = timed.get("outside_tolerance").is_some();
    failed(kind, message, named(if timed { "timing" } else { "what" }))
}

/// The operations a vector asks of with what no type of the world says.
const UNSAYABLE: [&str; 10] = [
    // A pattern's checksum there is none of, and a set of keys.
    "redact.rules",
    // A step or an `after` that is no whole number.
    "token.totp-code",
    "token.totp-check",
    // A year or a limit that is no number, and a limit there is not.
    "statement.options",
    // A count that is none, and an answer of a function of another shape.
    "messageformat.count",
    "messageformat.answer",
    // A share that is no whole number, and a preset there is not.
    "messageformat.pseudo",
    // A backoff or a draw of another shape.
    "problem.retry",
    // A severity or a status there is not.
    "problem.declared",
    // A tolerance below none, in part, or past what the world counts.
    "webhook.tolerance",
];

/// Notes that `operation` was asked what no value of the world's types says.
pub fn unsaid(operation: &str) {
    assert!(
        UNSAYABLE.contains(&operation),
        "{operation} is asked what no type of the world says"
    );
}

/// `value` under `name`, as a failure's detail.
pub fn named(name: &'static str) -> impl FnOnce(Value) -> Value {
    move |about| json!({ name: about })
}

/// What an operation that may ask the host comes to at each step.
pub enum Step<T> {
    /// It is done, with its answer or its failure.
    Done(Result<T, Failure>),
    /// It asks the host, and goes on when the task is answered.
    Asks(Task<T>),
}

/// An operation that waits for the host, and how it goes on.
pub struct Task<T> {
    question: String,
    goes_on: Box<dyn FnOnce(Value) -> Step<T>>,
}

impl<T> Task<T> {
    /// A task that asks `question` and goes on by `goes_on`.
    pub fn new(question: &Value, goes_on: impl FnOnce(Value) -> Step<T> + 'static) -> Self {
        Self {
            question: question.to_string(),
            goes_on: Box::new(goes_on),
        }
    }

    /// What it asks, as JSON.
    pub fn question(&self) -> &str {
        &self.question
    }

    /// The next step, once the question is answered with `answer`.
    pub fn answer(self, answer: &str) -> Step<T> {
        (self.goes_on)(serde_json::from_str(answer).unwrap())
    }
}

/// What a host answered a port with, `{ "ok" }` or `{ "error" }`.
pub fn ported<T: DeserializeOwned>(answer: Value) -> Result<T, String> {
    let Value::Object(mut fields) = answer else {
        panic!("a host answers an object");
    };
    match fields.remove("error") {
        Some(kind) => Err(kind.as_str().unwrap().to_owned()),
        None => Ok(serde_json::from_value(fields.remove("ok").unwrap()).unwrap()),
    }
}

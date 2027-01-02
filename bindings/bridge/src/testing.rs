//! What the tests share: the task a step asks, the answer a step is done
//! with, and an answer that holds secrets read with each in its place.

#![cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "openid",
    feature = "redact",
    feature = "schedule",
    feature = "session",
    feature = "token",
    feature = "webauthn",
    feature = "webhook"
))]

#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
use crate::Failure;
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
use crate::{Step, Task};

/// The JSON of `answer`, each `{ "secret": n }` in it the text of the
/// secret at that place: what a test compares with what it expects.
#[cfg(any(feature = "session", feature = "token"))]
pub(crate) fn shown(answer: &crate::secret::Answer) -> serde_json::Value {
    fn placed(value: serde_json::Value, secrets: &[crate::secret::Secret]) -> serde_json::Value {
        use serde_json::Value;
        match value {
            Value::Object(fields) => match fields.get("secret").and_then(Value::as_u64) {
                Some(place) if fields.len() == 1 => {
                    let secret = &secrets[usize::try_from(place).unwrap()];
                    Value::from(std::str::from_utf8(secret.expose()).unwrap())
                }
                _ => fields
                    .into_iter()
                    .map(|(name, field)| (name, placed(field, secrets)))
                    .collect(),
            },
            // No answer that holds a secret holds it in a list.
            other => other,
        }
    }
    placed(
        serde_json::from_str(answer.json()).unwrap(),
        answer.secrets(),
    )
}

/// The text of `secret`, which a test compares with what it expects.
#[cfg(any(feature = "redact", feature = "token"))]
pub(crate) fn text(secret: &crate::secret::Secret) -> &str {
    std::str::from_utf8(secret.expose()).unwrap()
}

/// The task `step` asks, where it asks one.
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
pub(crate) fn asked<T>(step: Step<T>) -> Task<T> {
    match step {
        Step::Asks(task) => task,
        Step::Done(_) => panic!("it asked nothing"),
    }
}

/// What `step` is done with, where it asks nothing.
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
pub(crate) fn done<T>(step: Step<T>) -> Result<T, Failure> {
    match step {
        Step::Done(done) => done,
        Step::Asks(task) => panic!("it asked {}", task.question()),
    }
}

/// `presented`, a request of an ID token whose credentials are written as
/// text, as a binding hands it over: each lent as a secret handle, and the
/// request naming its place.
#[cfg(feature = "openid")]
fn lent(presented: &serde_json::Value) -> (String, Vec<crate::secret::Secret>) {
    let mut request = presented.clone();
    let mut secrets = Vec::new();
    for field in ["token", "nonce", "access_token", "code"] {
        if let Some(value) = request.get(field).and_then(serde_json::Value::as_str) {
            let secret = crate::secret::Secret::new(value.as_bytes(), None);
            request[field] = secrets.len().into();
            secrets.push(secret);
        }
    }
    (request.to_string(), secrets)
}

/// The ID token `presented` checked, its credentials lent as handles.
#[cfg(feature = "openid")]
pub(crate) fn checked(presented: &serde_json::Value) -> Result<crate::openid::IdToken, Failure> {
    let (request, secrets) = lent(presented);
    crate::openid::check(&request, &secrets.iter().collect::<Vec<_>>())
}

/// The ID token `presented` screened, its credentials lent as handles.
#[cfg(feature = "openid")]
pub(crate) fn screened(presented: &serde_json::Value) -> Result<String, Failure> {
    let (request, secrets) = lent(presented);
    crate::openid::screen(&request, &secrets.iter().collect::<Vec<_>>())
}

/// Holds an operation handed an instant by `handed` to taking one alone, from
/// the first there is to the last: a bare count in either unit, a text, a
/// count with a fraction, a second member and a count past either end are each
/// a request it cannot read, and never another time.
#[cfg(any(
    feature = "openid",
    feature = "schedule",
    feature = "session",
    feature = "token",
    feature = "webauthn",
    feature = "webhook"
))]
pub(crate) fn instants_alone<T>(handed: impl Fn(&serde_json::Value) -> Result<T, crate::Failure>) {
    use serde_json::json;

    let unread = |given: &serde_json::Value| {
        handed(given)
            .err()
            .is_some_and(|failure| failure.kind == crate::Failure::REQUEST)
    };
    for milliseconds in [0, -377_705_023_201_000_i64, 253_402_207_200_999] {
        let given = json!({ "milliseconds": milliseconds });
        assert!(!unread(&given), "{given}");
    }
    for given in [
        json!(null),
        json!(1_800_000_000),
        json!(1_800_000_000_000_i64),
        json!("2027-01-15T08:00:00Z"),
        json!({}),
        json!({ "milliseconds": 0.5 }),
        json!({ "milliseconds": "0" }),
        json!({ "milliseconds": 0, "nanoseconds": 0 }),
        json!({ "milliseconds": -377_705_023_201_001_i64 }),
        json!({ "milliseconds": 253_402_207_201_000_i64 }),
    ] {
        assert!(unread(&given), "{given}");
    }
}

/// The instant `text` writes in RFC 3339, as JSON hands one over.
#[cfg(any(feature = "openid", feature = "schedule", feature = "webhook"))]
pub(crate) fn instant(text: &str) -> serde_json::Value {
    let at: jiff::Timestamp = text.parse().unwrap();
    serde_json::json!({ "milliseconds": at.as_millisecond() })
}

#[cfg(all(
    test,
    any(
        feature = "cassette",
        feature = "egress",
        feature = "messageformat",
        feature = "webhook"
    )
))]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "it asked nothing")]
    fn a_step_that_is_done_has_asked_nothing() {
        asked(Step::<()>::Done(Ok(())));
    }

    #[cfg(feature = "messageformat")]
    #[test]
    #[should_panic(expected = "it asked q")]
    fn a_step_that_asks_is_not_done() {
        use crate::task::{Answers, Ran, replayed};

        let _ = done(replayed(|_: &Answers| Ran::<()>::Asks("q".to_owned())));
    }
}

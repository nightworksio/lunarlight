//! What the tests share: the task a step asks, the answer a step is done
//! with, and an answer that holds secrets read with each in its place.

#![cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "openid",
    feature = "redact",
    feature = "session",
    feature = "token",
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
            Value::Array(items) => items
                .into_iter()
                .map(|item| placed(item, secrets))
                .collect(),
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

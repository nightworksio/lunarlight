//! What the tests of the question loop share: the task a step asks, and
//! the answer a step is done with.

#![cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]

use crate::{Failure, Step, Task};

/// The task `step` asks, where it asks one.
pub(crate) fn asked<T>(step: Step<T>) -> Task<T> {
    match step {
        Step::Asks(task) => task,
        Step::Done(_) => panic!("it asked nothing"),
    }
}

/// What `step` is done with, where it asks nothing.
pub(crate) fn done<T>(step: Step<T>) -> Result<T, Failure> {
    match step {
        Step::Done(done) => done,
        Step::Asks(task) => panic!("it asked {}", task.question()),
    }
}

/// `presented`, a request of an ID token whose credentials are written as
/// text, as a binding hands it over: each lent as a secret handle, and the
/// request naming its place.
#[cfg(feature = "webhook-id-token")]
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
#[cfg(feature = "webhook-id-token")]
pub(crate) fn checked(
    presented: &serde_json::Value,
) -> Result<crate::webhook::IdToken, Failure> {
    let (request, secrets) = lent(presented);
    crate::webhook::check_id_token(&request, &secrets.iter().collect::<Vec<_>>())
}

/// The ID token `presented` screened, its credentials lent as handles.
#[cfg(feature = "webhook-id-token")]
pub(crate) fn screened(presented: &serde_json::Value) -> Result<String, Failure> {
    let (request, secrets) = lent(presented);
    crate::webhook::screen_id_token(&request, &secrets.iter().collect::<Vec<_>>())
}

#[cfg(test)]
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

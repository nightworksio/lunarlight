//! Why a case a runner answers is refused: by the crate it runs, or for a
//! header of a request the crate made that no client sends.
//!
//! A crate that writes requests leaves a header the caller gave it to the
//! one rule every client holds a request to, so a case that gives such a
//! header is refused where a client would refuse to send it, and a vector
//! expects that refusal as it expects the crate's own: by its kind, and
//! for a header the byte it is at.

use lunarlight_http::{HeaderError, Request};
use serde_json::{Value, json};

/// Why a case is refused: the crate's error, or a header no client sends.
///
/// A runner names it over its crate's error, `Refused<Error>`, and `?`
/// turns that error into one.
///
/// ```
/// use lunarlight_http::{Method, Request};
/// use lunarlight_secret::SecretText;
/// use lunarlight_testkit::vectors::Refused;
/// use serde_json::json;
///
/// let request = Request::new(Method::Get, SecretText::plain("https://api.example/"))
///     .header("X-Note", SecretText::plain("a\r\nb"));
/// let refused = Refused::<String>::sendable(request).unwrap_err();
/// assert_eq!(refused.answer(|error| json!(error)), json!({ "error": "value", "at": 1 }));
/// ```
#[derive(Debug)]
pub enum Refused<E> {
    /// The crate refused the case, with its own error.
    Crate(E),
    /// The crate made a request with a header no client sends.
    Header(HeaderError),
}

impl<E> From<E> for Refused<E> {
    fn from(error: E) -> Self {
        Self::Crate(error)
    }
}

impl<E> Refused<E> {
    /// `request`, where every header it was given is one a client sends,
    /// as [`Headers::unsendable`](lunarlight_http::Headers::unsendable)
    /// says.
    ///
    /// # Errors
    ///
    /// [`Refused::Header`], with the first header no client sends.
    pub fn sendable(request: Request) -> Result<Request, Self> {
        match request.headers.unsendable() {
            Some(fault) => Err(Self::Header(fault)),
            None => Ok(request),
        }
    }

    /// What a vector expects of the refusal: the crate's error as
    /// `answered` writes it, or `{"error": <kind>, "at": <byte>}` for a
    /// header.
    pub fn answer(self, answered: impl FnOnce(E) -> Value) -> Value {
        match self {
            Self::Crate(error) => answered(error),
            Self::Header(fault) => json!({ "error": fault.kind(), "at": fault.at() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Method;
    use lunarlight_secret::SecretText;

    use super::*;

    fn request() -> Request {
        Request::new(Method::Get, SecretText::plain("https://api.example/"))
    }

    #[test]
    fn a_request_a_client_sends_is_handed_back_and_one_it_does_not_is_refused() {
        let sent = request().header("X-Note", SecretText::plain("a"));
        let kept = Refused::<String>::sendable(sent).unwrap();
        assert_eq!(
            kept.headers
                .get("X-Note")
                .map(|value| value.expose().as_str().to_owned()),
            Some("a".to_owned())
        );
        let unsent = request().header("X Note", SecretText::plain("a"));
        let refused = Refused::<String>::sendable(unsent).unwrap_err();
        assert_eq!(
            refused.answer(|error| json!(error)),
            json!({ "error": "name", "at": 1 })
        );
    }

    #[test]
    fn the_crate_s_error_is_answered_as_its_runner_writes_it() {
        let refused: Refused<&str> = "bad_token".into();
        assert!(matches!(refused, Refused::Crate("bad_token")));
        assert_eq!(
            refused.answer(|error| json!({ "error": error })),
            json!({ "error": "bad_token" })
        );
    }
}

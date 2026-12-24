//! The answer of a service as a vector writes it, and the response it is.
//!
//! A vector of a crate that reads a service's answers writes each answer
//! the same way, whichever service it is, so every runner of one reads it
//! as the one type and is handed the response a client would hold.

use lunarlight_http::{Headers, Response};
use serde::Deserialize;
use serde_json::Value;

/// A service's answer as a vector writes it: its `status`, its `headers`
/// as pairs in the order they arrived, and its `body`.
///
/// The body is a string where the vector writes the bytes that came, any
/// other JSON where it writes what they hold, and `null` where the body
/// was longer than was read, which `most_bytes` then names the limit of.
///
/// ```
/// use lunarlight_testkit::vectors::Answered;
///
/// let answered: Answered =
///     serde_json::from_str(r#"{ "status": 200, "body": { "ok": true } }"#).unwrap();
/// let response = answered.response();
/// assert_eq!(response.body.as_deref(), Some(&br#"{"ok":true}"#[..]));
/// ```
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answered {
    status: u16,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Value,
    most_bytes: Option<usize>,
}

impl Answered {
    /// The response a client holds of the answer.
    ///
    /// # Panics
    ///
    /// Where the body is `null` and no `most_bytes` says within how many
    /// bytes it was read: a vector that leaves a body out says why.
    #[must_use]
    pub fn response(self) -> Response {
        let headers = Headers::received(self.headers);
        let text = match self.body {
            Value::Null => None,
            Value::String(text) => Some(text),
            written => Some(written.to_string()),
        };
        let Some(text) = text else {
            assert!(
                self.most_bytes.is_some(),
                "a body longer than is read names the most bytes read"
            );
            return Response {
                body: None,
                most: self.most_bytes.unwrap_or_default(),
                ..Response::new(self.status, headers, "")
            };
        };
        Response::new(self.status, headers, text)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn answered(written: Value) -> Answered {
        serde_json::from_value(written).unwrap()
    }

    #[test]
    fn a_body_is_the_text_written_or_the_json_it_holds() {
        let text = answered(json!({ "status": 503, "body": "<html>" })).response();
        assert_eq!(text.status, 503);
        assert_eq!(text.body.as_deref(), Some(&b"<html>"[..]));
        assert_eq!(text.most, usize::MAX);
        assert_eq!(text.headers.iter().count(), 0);
        let held = answered(json!({ "status": 200, "body": [1, "a"] })).response();
        assert_eq!(held.body.as_deref(), Some(&br#"[1,"a"]"#[..]));
        let empty = answered(json!({ "status": 204, "body": "" })).response();
        assert_eq!(empty.body.as_deref(), Some(&b""[..]));
    }

    #[test]
    fn the_headers_are_held_in_the_order_they_arrived() {
        let read = answered(json!({
            "status": 429,
            "headers": [["Retry-After", "7"], ["X-Left", "0"]],
            "body": "",
        }))
        .response();
        let headers: Vec<_> = read
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.expose().to_string()))
            .collect();
        assert_eq!(
            headers,
            [("Retry-After", "7".to_owned()), ("X-Left", "0".to_owned())]
        );
    }

    #[test]
    fn a_body_longer_than_was_read_is_absent_and_names_the_limit() {
        let long = answered(json!({ "status": 200, "body": null, "most_bytes": 64 })).response();
        assert_eq!(long.status, 200);
        assert_eq!(long.body, None);
        assert_eq!(long.most, 64);
    }

    #[test]
    #[should_panic(expected = "names the most bytes read")]
    fn a_body_left_out_with_no_limit_is_a_vector_to_mend() {
        let _ = answered(json!({ "status": 200, "body": null })).response();
    }

    #[test]
    fn a_member_the_shape_does_not_name_is_refused() {
        let written = json!({ "status": 200, "body": "", "extra": 1 });
        assert!(serde_json::from_value::<Answered>(written).is_err());
    }
}

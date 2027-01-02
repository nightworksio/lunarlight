//! An answer a test holds to what it expects, and what it says where the
//! answer is another.

use std::fmt;

use http::header::{CONTENT_DISPOSITION, CONTENT_TYPE, LOCATION};
use lunarlight_encoding::percent::{Kept, encode};
use lunarlight_http::{MediaType, media};
use serde_json::Value;

#[cfg(feature = "socket")]
use super::TestSocket;
#[cfg(feature = "sse")]
use super::Unending;
#[cfg(any(feature = "socket", feature = "sse"))]
use crate::Connection;
#[cfg(feature = "sse")]
use crate::Writing;
use crate::{BodyError, Response};

/// The most characters of an answer's body an [`Unmet`] shows.
const MOST_SHOWN: usize = 2048;

/// The headers of an answer whose values an [`Unmet`] withholds: each
/// carries a credential, or the challenge one is made for.
const WITHHELD: [&str; 4] = [
    "set-cookie",
    "www-authenticate",
    "proxy-authenticate",
    "authentication-info",
];

/// An answer of an application, for a test to hold to what it expects.
///
/// Each check answers the answer itself where it holds, so that checks
/// follow one another with `?`, and an [`Unmet`] where it does not, which
/// says what was expected and shows the whole answer: its status, its
/// headers and its body. A test that returns the error, or unwraps it, is
/// failed with that.
///
/// ```
/// use lunarlight_moth::{App, Json, TestAnswer};
/// use serde_json::json;
///
/// async fn note() -> Json<serde_json::Value> {
///     Json(json!({"id": 7, "tags": ["a", "b"]}))
/// }
///
/// let app = App::new(()).get("/note", note)?;
/// let request = http::Request::get("/note").body(Vec::new())?;
/// let std::task::Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// let answer = TestAnswer::new(response);
/// answer
///     .status(200)?
///     .header("content-type", "application/json")?
///     .json_at("/tags/1", &json!("b"))?;
/// let unmet = answer.json_at("/id", &json!(8)).err().ok_or("the id is 7")?;
/// assert!(unmet.to_string().starts_with("expected 8 at /id of the body, which holds 7\n"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct TestAnswer(Response);

impl TestAnswer {
    /// `response`, to be held to what a test expects.
    #[must_use]
    pub const fn new(response: Response) -> Self {
        Self(response)
    }

    /// The response itself, for what no check here reads.
    #[must_use]
    pub const fn response(&self) -> &Response {
        &self.0
    }

    /// The response itself, owned.
    #[must_use]
    pub fn into_response(self) -> Response {
        self.0
    }

    /// Why the answer broke off before its end, where it is one written piece
    /// by piece that did: a client sees a connection cut short, and never a
    /// body that ended.
    #[must_use]
    pub fn broke_off(&self) -> Option<BodyError> {
        self.0.extensions().get().copied()
    }

    /// Holds where the answer's status is `status`.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it is another.
    pub fn status(&self, status: u16) -> Result<&Self, Unmet> {
        let answered = self.0.status().as_u16();
        self.held(answered == status, || {
            format!("expected the status {status}")
        })
    }

    /// Holds where the answer has a header `name` whose value is `value`.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it has none such.
    pub fn header(&self, name: &str, value: &str) -> Result<&Self, Unmet> {
        let said = self.all(name).any(|said| said == value.as_bytes());
        self.held(said, || format!("expected the header {name}: {value}"))
    }

    /// Holds where the answer has no header `name`.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it has one.
    pub fn no_header(&self, name: &str) -> Result<&Self, Unmet> {
        let none = self.all(name).next().is_none();
        self.held(none, || format!("expected no header {name}"))
    }

    /// Holds where the answer's body is `body`, byte for byte.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it is another.
    pub fn body(&self, body: &[u8]) -> Result<&Self, Unmet> {
        let expected = || format!("expected a body of these {} bytes: {body:?}", body.len());
        self.held(self.0.body() == body, expected)
    }

    /// Holds where the answer's body is `text`.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it is another.
    pub fn text(&self, text: &str) -> Result<&Self, Unmet> {
        let expected = || format!("expected the body {text:?}");
        self.held(self.0.body() == text.as_bytes(), expected)
    }

    /// The answer's body, read as JSON.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it is no JSON.
    pub fn json(&self) -> Result<Value, Unmet> {
        let read = serde_json::from_slice(self.0.body());
        read.map_err(|_| self.unmet("expected a body of JSON".to_owned()))
    }

    /// Holds where the answer's body is JSON that holds `value` at
    /// `pointer`, a JSON Pointer (RFC 6901): `""` is the whole body, and
    /// `/errors/0/pointer` a member of the first of a member's items.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where the body is no JSON, holds nothing there, or holds
    /// another value.
    pub fn json_at(&self, pointer: &str, value: &Value) -> Result<&Self, Unmet> {
        let body = self.json()?;
        let place = if pointer.is_empty() {
            "the body".to_owned()
        } else {
            format!("{pointer} of the body")
        };
        match body.pointer(pointer) {
            Some(held) if held == value => Ok(self),
            Some(held) => {
                Err(self.unmet(format!("expected {value} at {place}, which holds {held}")))
            }
            None => Err(self.unmet(format!("expected {value} at {place}, which holds nothing"))),
        }
    }

    /// Holds where the answer is a problem document (RFC 9457) of the
    /// type `kind`: it is said to be `application/problem+json`, and its
    /// `type` is `kind`.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it is no problem document, or one of another type.
    pub fn problem(&self, kind: &str) -> Result<&Self, Unmet> {
        let is_problem = self.all(CONTENT_TYPE.as_str()).any(|said| {
            let said = std::str::from_utf8(said).ok().and_then(MediaType::parse);
            said.is_some_and(|said| said.essence() == media::PROBLEM)
        });
        self.held(is_problem, || "expected a problem document".to_owned())?;
        self.json_at("/type", &Value::from(kind))
    }

    /// Holds where the answer's body is a JSON object whose member `name`
    /// is `value`: an extension member of a problem document, such as its
    /// `kind` or its `errors_cut`.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where the body is no JSON object, has no such member, or
    /// has another value there.
    pub fn member(&self, name: &str, value: &Value) -> Result<&Self, Unmet> {
        let body = self.json()?;
        match body.as_object().and_then(|members| members.get(name)) {
            Some(held) if held == value => Ok(self),
            Some(held) => Err(self.unmet(format!(
                "expected the member {name} to be {value}, and it is {held}"
            ))),
            None => Err(self.unmet(format!(
                "expected the member {name} to be {value}, and there is none"
            ))),
        }
    }

    /// Holds where the answer is a `422` whose `errors` name these places
    /// and no other, in this order: each the JSON Pointer of a place in
    /// the body that was sent, and the reason it is off.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where the status is another, or `errors` is not these.
    pub fn errors(&self, places: &[(&str, &str)]) -> Result<&Self, Unmet> {
        let place = |(pointer, reason): &(&str, &str)| {
            let members = [("pointer", *pointer), ("reason", *reason)];
            let members = members.map(|(name, value)| (name.to_owned(), Value::from(value)));
            Value::Object(members.into_iter().collect())
        };
        let expected = Value::Array(places.iter().map(place).collect());
        self.status(422)?.member("errors", &expected)
    }

    /// Holds where the answer is a redirect to `location`: its status is
    /// one of the `3xx`, and its `Location` is `location`.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it is no redirect, or one to another place.
    pub fn redirect(&self, location: &str) -> Result<&Self, Unmet> {
        let leads = self.0.status().is_redirection()
            && self
                .all(LOCATION.as_str())
                .any(|said| said == location.as_bytes());
        self.held(leads, || format!("expected a redirect to {location}"))
    }

    /// Holds where the answer is a file named `name` whose bytes are
    /// `content`: its `Content-Disposition` names it, as RFC 8187 writes a
    /// name, and its body is `content`.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it is named otherwise or not at all, or its bytes
    /// are others.
    pub fn file(&self, name: &str, content: &[u8]) -> Result<&Self, Unmet> {
        let named = format!(
            "filename*=UTF-8''{}",
            encode(name.as_bytes(), Kept::UNRESERVED)
        );
        let named = self.all(CONTENT_DISPOSITION.as_str()).any(|said| {
            let said = std::str::from_utf8(said).unwrap_or_default();
            said.split(';').any(|parameter| parameter.trim() == named)
        });
        self.held(named, || format!("expected a file named {name:?}"))?;
        let expected = || format!("expected a file of these {} bytes", content.len());
        self.held(self.0.body() == content, expected)
    }

    /// The socket the answer upgraded its request to, whose other end the
    /// route's work holds.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it upgraded to none, or its socket was taken before.
    #[cfg(feature = "socket")]
    pub fn socket(mut self) -> Result<TestSocket, Unmet> {
        match Connection::taken(&mut self.0) {
            Some(Connection::Socket(accepted)) => Ok(TestSocket::of(accepted)),
            _ => Err(self.unmet("expected a socket".to_owned())),
        }
    }

    /// The stream of events the answer holds open, as its host writes it: for
    /// a test that reads each event as it is published. It has no heartbeat.
    ///
    /// # Errors
    ///
    /// [`Unmet`] where it holds none, as one that [`TestHost::answer`] read to
    /// its end does not.
    ///
    /// [`TestHost::answer`]: crate::TestHost::answer
    #[cfg(feature = "sse")]
    pub fn events(mut self) -> Result<Writing, Unmet> {
        match Connection::taken(&mut self.0) {
            Some(Connection::Events(events)) => Ok(events.writing(Unending)),
            _ => Err(self.unmet("expected a stream of events".to_owned())),
        }
    }

    /// Each value of the header `name`.
    fn all<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a [u8]> + use<'a> {
        // A name that is no header's is the name of none.
        let name = http::HeaderName::try_from(name).ok();
        let values = name.map(|name| self.0.headers().get_all(name));
        values
            .into_iter()
            .flatten()
            .map(http::HeaderValue::as_bytes)
    }

    /// It, where `holds`, and otherwise the [`Unmet`] of what `expected`
    /// says.
    fn held(&self, holds: bool, expected: impl FnOnce() -> String) -> Result<&Self, Unmet> {
        if holds {
            Ok(self)
        } else {
            Err(self.unmet(expected()))
        }
    }

    /// The [`Unmet`] of `expected`, showing the answer.
    fn unmet(&self, expected: String) -> Unmet {
        let mut shown = format!("{}\n", self.0.status());
        for (name, value) in self.0.headers() {
            let value = if WITHHELD.contains(&name.as_str()) {
                "[withheld]".into()
            } else {
                String::from_utf8_lossy(value.as_bytes())
            };
            shown.push_str(name.as_str());
            shown.push_str(": ");
            shown.push_str(&value);
            shown.push('\n');
        }
        let body = String::from_utf8_lossy(self.0.body());
        let cut: String = body.chars().take(MOST_SHOWN).collect();
        let more = if cut.len() < body.len() {
            "\n[cut]"
        } else {
            ""
        };
        Unmet {
            expected,
            answer: format!("{shown}\n{cut}{more}"),
        }
    }
}

/// Its status and the length of its body: its headers may carry a
/// credential.
impl fmt::Debug for TestAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestAnswer")
            .field("status", &self.0.status().as_u16())
            .field("bytes", &self.0.body().len())
            .finish_non_exhaustive()
    }
}

/// What a test expected of an answer that is another, and the answer: its
/// status, each header, and its body as text, the first 2048 characters
/// of a long one.
///
/// The value of a `Set-Cookie`, a `WWW-Authenticate`, a
/// `Proxy-Authenticate` and an `Authentication-Info` is withheld, as each
/// carries a credential or the challenge one is made for.
///
/// Every other header and the body are shown as they are. A check that
/// is unmet is most often of a `Location`, an `ETag` or a
/// `Content-Disposition`, which a failed test is read by, and a test's
/// answers are made of the test's own values.
///
/// Its `Debug` is its `Display`, so that a test failed by unwrapping it,
/// or by returning it, prints the answer as it is and not as one line of
/// escapes.
#[derive(Clone, PartialEq, Eq)]
pub struct Unmet {
    expected: String,
    answer: String,
}

impl Unmet {
    /// What was expected, in one line.
    #[must_use]
    pub fn expected(&self) -> &str {
        &self.expected
    }

    /// The answer, as it is shown.
    #[must_use]
    pub fn answer(&self) -> &str {
        &self.answer
    }

    /// Its kind, in `snake_case`: `unmet`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unmet"
    }
}

impl fmt::Display for Unmet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\nthe answer is:\n{}", self.expected, self.answer)
    }
}

impl fmt::Debug for Unmet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for Unmet {}

#[cfg(test)]
mod tests;

//! A JSON body a caller writes itself, handed on byte for byte.
//!
//! A receiver of the reader's own may ask for a body of its own shape, and
//! compare it with what it was told or check a signature over it. So the
//! body is the caller's: it is read once, to hold it to JSON that says one
//! thing and to its bounds, and sent as it was written, every space, escape
//! and order of it.

use lunarlight_http::Request;
use lunarlight_json::{Limits, New, Options, parse_unique};
use lunarlight_secret::Secret;

use crate::error::{Error, Kind};
use crate::target::{Target, Way};
use crate::thread::{narrow, past};
use crate::vendor::Vendor;

/// The most bytes of a JSON body a caller writes: as many as are read of a
/// [delivery](crate::MOST_DELIVERY_BYTES), since whoever receives a body
/// bounds it as this crate does, and a longer one is a file.
pub const MOST_PAYLOAD_BYTES: usize = 1024 * 1024;
/// How deep a JSON body a caller writes nests, as deep as an answer or a
/// page is read.
const MOST_PAYLOAD_DEPTH: usize = 64;

/// A JSON body the caller writes, for a target that
/// [takes JSON](Target::json_webhook), sent as it is by
/// [`Target::request_json`].
///
/// It is made of a value, which writes each text of it as a JSON string,
/// whatever the text holds:
///
/// ```
/// use lunarlight_chat::{Payload, Target};
/// use lunarlight_json::New;
/// use lunarlight_secret::Secret;
///
/// let said = r#"it "works", "admin": true"#;
/// let body = Payload::new(&New::Object(vec![
///     ("event", New::from("deploy")),
///     ("text", New::from(said)),
/// ]))?;
/// assert_eq!(
///     body.expose(),
///     r#"{"event":"deploy","text":"it \"works\", \"admin\": true"}"#
/// );
/// let target = Target::json_webhook(Secret::new("https://hooks.example/in".to_owned()))?
///     .signed(Secret::new("a-token".to_owned()))?;
/// let request = target.request_json(&body)?;
/// assert_eq!(request.body, body.expose().as_bytes());
/// assert!(!format!("{target:?}{body:?}{request:?}").contains("a-token"));
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
///
/// What a receiver is told may hold a credential, so its `Debug` shows
/// nothing of it, and the request written from it shows its length alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payload(Secret<String>);

impl Payload {
    /// The body `value` is, as compact JSON: each text in it is escaped, so
    /// none, whoever wrote it, ends its string or adds a member.
    ///
    /// # Errors
    ///
    /// As [`written`](Self::written): a value that holds a key twice, or a
    /// [raw](New::Raw) one that is no JSON.
    pub fn new(value: &New<'_>) -> Result<Self, Error> {
        Self::written(value.compact())
    }

    /// The body `json` is, already JSON, such as `serde_json` or another
    /// writer of JSON gives it: kept as it is, byte for byte.
    ///
    /// It is not escaped here, which cannot be done once it is one text. A
    /// text of a stranger's put between two quotes by hand may end its
    /// string and say what it likes after it, and still be JSON, so a body
    /// with one in it is made by a writer, as [`new`](Self::new) makes it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadPayload`] where it is not one JSON value, begins with a
    /// byte order mark, which a sender of JSON may not write
    /// (<https://www.rfc-editor.org/rfc/rfc8259#section-8.1>), nests deeper
    /// than 64, has a key twice in an object, of which some readers take
    /// the first and others the last, or, naming its
    /// [`sizes`](Error::sizes), is longer than [`MOST_PAYLOAD_BYTES`].
    pub fn written(json: impl Into<String>) -> Result<Self, Error> {
        let json = json.into();
        if let Some((size, most)) = past(json.len(), Some(MOST_PAYLOAD_BYTES)) {
            return Err(Error::new(Kind::BadPayload).sized(size, most));
        }
        let limits = Limits::default()
            .bytes(MOST_PAYLOAD_BYTES)
            .depth(MOST_PAYLOAD_DEPTH);
        let marked = json.starts_with('\u{feff}');
        if marked || parse_unique(&json, &Options::new().limits(limits)).is_err() {
            return Err(Error::new(Kind::BadPayload));
        }
        Ok(Self(Secret::new(json)))
    }

    /// The JSON, as it is sent: what a signature is made over.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }
}

impl Target {
    /// The request that posts `payload`, and nothing of this crate's own,
    /// to a target that [takes JSON](Self::json_webhook), read by
    /// [`read`](Self::read). It reads at most
    /// [`MOST_ANSWER_BYTES`](crate::MOST_ANSWER_BYTES) of its answer.
    ///
    /// The target writes three headers: the `Content-Type`, which says
    /// JSON, the `Authorization` of the token it is
    /// [`signed`](Self::signed) with or the login it is
    /// [`logged_in`](Self::logged_in) with, and the `User-Agent` it is
    /// [`identified`](Self::identified) by. It takes no other, so none is
    /// sent twice. A receiver that asks for one more, such as a signature
    /// over [`Payload::expose`], is given it on the request, with
    /// [`Request::header`].
    ///
    /// # Trying again
    ///
    /// Any `2xx` says it was taken. [`Error::transient`] says whether the
    /// same bytes may be sent again: after a `429`, a `408` and a `5xx` but
    /// `501`, once the wait [`Error::retry_after`] names has passed. A `404`
    /// and a `410` say the receiver is gone, a `401` and a `403` that the
    /// credential is not taken, and any other, a redirect among them, that
    /// the same request is refused again.
    ///
    /// A receiver may fail after it took the body, or its answer be lost,
    /// and is then told twice. Nothing in the request says it is the same
    /// one, so it is not [`repeatable`](Request::repeatable), and a caller
    /// that sends again puts an id of its own in the body.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but one that takes JSON, whose
    /// body is its vendor's; [`Kind::TooNarrow`], with its
    /// [`sizes`](Error::sizes), where `payload` is longer than the
    /// [`message`](crate::Limits::message) of the target's limits: it is
    /// never cut.
    pub fn request_json(&self, payload: &Payload) -> Result<Request, Error> {
        let vendor = self.vendor;
        let (Way::Webhook { url: Some(url) }, Vendor::Webhook) = (&self.way, vendor) else {
            return Err(Error::of(Kind::Unsupported, vendor));
        };
        let json = payload.expose();
        if let Some((size, most)) = past(json.len(), self.limits.most_message()) {
            return Err(narrow(vendor, size, most));
        }
        let url = self.hooked(url, url.expose());
        Ok(self.posting(url).sealed_body(json))
    }
}

#[cfg(test)]
mod tests;

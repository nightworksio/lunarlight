//! A JSON document: a request's body read as a type of the application's,
//! and an answer written as one.

use std::any::type_name;
use std::fmt;
use std::sync::Arc;

use http::header::CONTENT_TYPE;
use lunarlight_http::{MediaType, media};
use lunarlight_json::strict::{self, ReadError};
use lunarlight_json::{Options, parse_unique};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::answer::{Answer, Answered, written};
use crate::extract::Extract;
use crate::incoming::Incoming;
use crate::refusal::Refusal;
use crate::wiring::Wiring;

/// A JSON document of a `T`: as an argument of a handler, the request's
/// body read as one, and as what it answers, its value written as one.
///
/// # Read
///
/// A body is read only where the request says it is JSON: its one
/// `Content-Type` is `application/json` or a type with the `+json` suffix,
/// or it is refused as [`Refusal::Media`]. A form a page on another site
/// posts can send any text as `text/plain` with no question asked of the
/// application first, so a body said to be anything else is never read as
/// JSON, and a request that changes something cannot be forged that way.
///
/// The document is then read twice, both times whole. First as
/// `lunarlight-json` reads a stranger's text, within the application's
/// [`Limits::most_json`](crate::Limits::most_json): a body longer than its
/// bytes or deeper than its depth, one that is no JSON, or one with an
/// object that names a member twice, is refused as [`Refusal::Json`] with
/// the reader's own kind, a `413` where it is too long and a `400`
/// otherwise. Of two members of one name, one reader takes the first and
/// another the last, so such a body says two things, and the one this
/// application acts on may not be the one another part of the system
/// checked. Then through serde into `T`, as `lunarlight_json::strict`
/// reads it, a struct from an object alone: a document that is not a `T`
/// is refused as [`Refusal::Unfit`], by its line and column, and never by
/// what it holds, which may be a credential. A body that is no UTF-8 is
/// refused as [`Refusal::Text`]. A byte order mark before the document is
/// passed over, as RFC 8259 lets a reader do.
///
/// # Written
///
/// A `Json` a handler answers with is a `200` of `application/json`, its
/// value written by `serde_json`; one with a status beside it, as
/// `(StatusCode::CREATED, Json(note))`, answers with that status. A value
/// that cannot be written as JSON, such as a map whose keys are not text,
/// answers as [`Refusal::Unwritten`], a fault of the application's.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, Json};
/// use serde::{Deserialize, Serialize};
///
/// #[derive(Deserialize, Serialize)]
/// struct Note {
///     text: String,
/// }
///
/// async fn shout(Json(note): Json<Note>) -> Json<Note> {
///     Json(Note { text: note.text.to_uppercase() })
/// }
///
/// let app = App::new(()).post("/shout", shout)?;
/// let request = http::Request::post("/shout")
///     .header("content-type", "application/json")
///     .body(br#"{"text":"hi"}"#.to_vec())?;
/// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!(response.status(), 200);
/// assert_eq!(response.body(), br#"{"text":"HI"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Json<T>(pub T);

/// The type it holds alone: its value is the request's or the answer's,
/// either of which may carry a credential.
impl<T> fmt::Debug for Json<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Json({})", type_name::<T>())
    }
}

impl<C, T: DeserializeOwned> Extract<C> for Json<T> {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::whole_body("a JSON document")
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        Self::of(incoming.json()?)
    }
}

impl<T: DeserializeOwned> Json<T> {
    /// `text`, a document [`Incoming::json`] let through, as a `T`.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unfit`] where it is not one.
    pub fn of(text: &str) -> Result<Self, Refusal> {
        let read = strict::from_str(text);
        read.map(Self).map_err(|unfit: ReadError| Refusal::Unfit {
            line: unfit.line(),
            column: unfit.column().unwrap_or_default(),
        })
    }
}

impl Incoming {
    /// Its body as the JSON it says it is, read by nobody into any type: for
    /// an extractor that holds the document to something first, and then
    /// reads it with [`Json::of`]. It is without a byte order mark.
    ///
    /// It costs one reading of the body, as [`Json`] says the first of its two.
    ///
    /// # Errors
    ///
    /// [`Refusal::Media`], [`Refusal::Text`] and [`Refusal::Json`], each where
    /// [`Json`] says.
    pub fn json(&self) -> Result<&str, Refusal> {
        if !said_json(self) {
            return Err(Refusal::Media {
                expected: media::JSON,
            });
        }
        let text = std::str::from_utf8(self.body()).map_err(|_| Refusal::Text)?;
        let options = Options::new().limits(self.limits().most_json());
        parse_unique(text, &options).map_err(|fault| Refusal::Json { fault })?;
        Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
    }
}

/// Whether `incoming` says its body is JSON, in one `Content-Type`: of two,
/// which one is meant cannot be told.
fn said_json(incoming: &Incoming) -> bool {
    let mut said = incoming.headers().get_all(CONTENT_TYPE).iter();
    let (Some(first), None) = (said.next(), said.next()) else {
        return false;
    };
    first
        .to_str()
        .ok()
        .and_then(MediaType::parse)
        .is_some_and(|media| media.is_json())
}

impl<T: Serialize> Answer for Json<T> {
    fn answer(self) -> Answered {
        match serde_json::to_vec(&self.0) {
            Ok(body) => written(media::JSON, body).answer(),
            Err(_) => Refusal::Unwritten.answer(),
        }
    }
}

#[cfg(test)]
mod tests;

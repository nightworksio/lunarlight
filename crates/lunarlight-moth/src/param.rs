//! One parameter of a route's path, by a type that names it, so that a
//! route whose template does not name it is refused before it is served.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use lunarlight_http::multipart::safe_name;
use lunarlight_http::percent::decode_text;

use crate::extract::{Extract, read};
use crate::incoming::Incoming;
use crate::messages;
use crate::refusal::Refusal;
use crate::wiring::{Need, Wiring};

/// A parameter of a route's path, as a type of the application's: the
/// name a template gives it, and what its value is read as.
///
/// A handler takes it as a [`Param`], so a route whose template does not
/// name it is refused as the application starts, and not as the first
/// request asks for it.
pub trait Parameter {
    /// The parameter's name, as the template writes it between braces.
    const NAME: &str;

    /// What its value is read as.
    type Value: FromStr;
}

/// The value of the one parameter of the route's path that `P` names,
/// decoded as [`Path`](crate::Path) decodes one and read as its type.
///
/// A value that does not decode to text, or holds a control character,
/// refuses the request as [`Refusal::Parameter`], and one that is not a
/// [`Parameter::Value`] as [`Refusal::Unreadable`].
///
/// A decoded value may hold what its path could not: `%2F` is a `/`, so
/// `/files/..%2F..%2Fetc` hands a parameter `../../etc`, as every router
/// does. A value that names one thing in a place, a file in a directory or
/// a key under a prefix, is read as a [`Segment`], which refuses it.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, Param, Parameter, Runs};
///
/// /// The note a path names.
/// struct NoteId;
///
/// impl Parameter for NoteId {
///     const NAME: &str = "id";
///     type Value = u32;
/// }
///
/// async fn show(Param(id): Param<NoteId>) -> String {
///     format!("note {id}")
/// }
///
/// let app = App::new(()).get("/notes/{id}", show)?;
/// let request = http::Request::get("/notes/7").body(Vec::<u8>::new())?;
/// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!(response.body(), b"note 7");
///
/// let misnamed = App::new(()).get("/notes/{note}", show)?;
/// let Poll::Ready(Err(refused)) = lunarlight_port::poll_once(misnamed.start(Runs::nothing())) else {
///     return Err("the template does not name what the handler takes".into());
/// };
/// assert_eq!(
///     refused.to_string(),
///     "the application lacks what its routes take: \
///      GET /notes/{note} takes the path's `id`, which its template does not name"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Param<P: Parameter>(pub P::Value);

/// The parameter's name alone: a value of a path may be a token.
impl<P: Parameter> fmt::Debug for Param<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Param").field(&P::NAME).finish()
    }
}

impl<C, P: Parameter> Extract<C> for Param<P> {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Need::parameter(P::NAME))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let written = incoming.value(P::NAME).ok_or_else(|| Refusal::Unwired {
            need: Need::parameter(P::NAME),
        })?;
        let value = decoded(P::NAME, written)?;
        read(P::NAME, &value).map(Self)
    }
}

/// The value `written` of the parameter `name`, decoded.
///
/// # Errors
///
/// [`Refusal::Parameter`] where it does not decode to text, or holds a
/// control character: NUL, a line's end or another, which no route means and
/// which a value written into a header or a log would end a line with.
pub(crate) fn decoded(name: &str, written: &str) -> Result<String, Refusal> {
    let refused = || Refusal::Parameter {
        name: name.to_owned(),
    };
    let value = decode_text(written).map_err(|_| refused())?;
    if value.chars().any(char::is_control) {
        return Err(refused());
    }
    Ok(value)
}

/// A value that can be one segment of a path, whole and as it is: the name
/// of a file in a directory, or of a key under a prefix, which a handler
/// joins to a place of its own.
///
/// It is read as `lunarlight-http`'s `multipart::safe_name` reads a file's
/// name: it is not empty, holds no `/`, `\` or control character, and is not
/// made of dots alone, as `.` and `..` are. Nothing is taken out of a value
/// to make it one; a value that is not is refused, so a [`Param`] of it
/// answers [`Refusal::Unreadable`].
///
/// ```
/// use lunarlight_moth::Segment;
///
/// assert_eq!("notes.txt".parse::<Segment>()?.as_str(), "notes.txt");
/// assert!("../../etc".parse::<Segment>().is_err());
/// assert!("..".parse::<Segment>().is_err());
/// # Ok::<(), lunarlight_moth::SegmentError>(())
/// ```
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Segment(String);

impl Segment {
    /// The value, as it is.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The value, as an owned text.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl FromStr for Segment {
    type Err = SegmentError;

    fn from_str(value: &str) -> Result<Self, SegmentError> {
        safe_name(value)
            .map(|value| Self(value.to_owned()))
            .ok_or(SegmentError)
    }
}

/// How long it is, and nothing of it: a value of a path may be a token.
impl fmt::Debug for Segment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Segment")
            .field("length", &self.0.len())
            .finish_non_exhaustive()
    }
}

/// A value that cannot be one segment of a path, as [`Segment`] says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentError;

impl SegmentError {
    /// The kind of the error, `segment`, the same in every language.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        "segment"
    }
}

lunarlight_said::says!(SegmentError => messages::segment_refused());

impl std::error::Error for SegmentError {}

#[cfg(test)]
mod tests;

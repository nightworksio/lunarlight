//! What a handler answers with, and what the application makes of it.

use std::convert::Infallible;
use std::fmt;

use http::header::{ALLOW, CONTENT_TYPE, VARY};
use http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use lunarlight_http::{coding, is_token, media};
#[cfg(feature = "problem")]
use lunarlight_problem::Problem;

#[cfg(feature = "compression")]
use crate::packed::stands_for_body;
use crate::refusal::Refusal;

/// A response, as the `http` crate holds one, with its whole body: what an
/// application answers a request with, and what a host sends.
pub type Response = http::Response<Vec<u8>>;

/// What a text is answered as.
const TEXT: &str = "text/plain; charset=utf-8";

/// What a handler answered: a response, or a refusal or a problem the
/// application's pipeline writes as its answer.
///
/// It is made by [`Answer::answer`], from whatever a handler returns.
pub struct Answered(pub(crate) Outcome);

impl Answered {
    /// The same answer, with the header `name` of `value` in place of any of
    /// its name: for an answer made of another, such as a file served under a
    /// policy of its own. A refusal or a problem is the application's to write,
    /// and is left as it is.
    #[must_use]
    pub fn header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        if let Outcome::Response(response) = &mut self.0 {
            response.headers_mut().insert(name, value);
        }
        self
    }

    /// The same answer, a `304`, standing for a body of `length` bytes said to
    /// be `media`, which the application's pipeline would have packed.
    ///
    /// A `304` says neither, and its client holds the answer as it was packed,
    /// whose entity tag is weak. Told of the body, the pipeline writes the
    /// `304` the tag and the `Vary` the whole answer has. [`File`](crate::File)
    /// and `Cached` say it themselves: this is for an answer made elsewhere.
    ///
    /// It is not said of a `304` for a body that was packed beforehand, which
    /// the pipeline leaves as it is, its tag among it. An application that
    /// packs nothing is told nothing by it, and a refusal or a problem is left
    /// as it is.
    #[must_use]
    pub fn standing_for(mut self, length: usize, media: &str) -> Self {
        if let Outcome::Response(response) = &mut self.0 {
            stands_for_body(response, length, HeaderValue::from_str(media).ok());
        }
        self
    }
}

/// Nothing is packed without the feature, so nothing is kept of the body.
#[cfg(not(feature = "compression"))]
fn stands_for_body(_: &mut Response, _: usize, _: Option<HeaderValue>) {}

/// What an [`Answered`] holds.
pub(crate) enum Outcome {
    /// A response, sent as it is.
    Response(Response),
    /// A refusal, which the application answers for.
    Refused(Refusal),
    /// A problem of the application's own, which its pipeline writes.
    #[cfg(feature = "problem")]
    Problem(Problem),
}

/// Its status, its refusal or its problem's code, and never a body: a
/// response's may carry a token it hands out.
impl fmt::Debug for Answered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Answered");
        match &self.0 {
            Outcome::Response(response) => shown.field("status", &response.status()),
            Outcome::Refused(refusal) => shown.field("refusal", refusal),
            #[cfg(feature = "problem")]
            Outcome::Problem(problem) => shown.field("problem", &problem.code()),
        };
        shown.finish_non_exhaustive()
    }
}

/// What a handler may return: anything it answers a request with.
///
/// A response is sent as it is. A text answers `200` as
/// `text/plain; charset=utf-8`, bytes answer `200` as
/// `application/octet-stream`, a [`Json`](crate::Json) answers `200` as
/// `application/json`, a status alone answers with no body, and `()`
/// answers `204`. A [`Refusal`] is answered as the application answers
/// its own, a `lunarlight_problem::Problem` as the application's pipeline
/// writes one, and a `Result` as whichever it holds, so a handler returns
/// `Result<T, Refusal>` or `Result<T, Problem>` and refuses with `?`. A
/// status beside an answer, `(StatusCode::CREATED, text)`, is the status of
/// its response, and does not change a refusal's or a problem's.
pub trait Answer {
    /// The answer.
    fn answer(self) -> Answered;
}

impl Answer for Answered {
    fn answer(self) -> Answered {
        self
    }
}

impl Answer for Response {
    fn answer(self) -> Answered {
        Answered(Outcome::Response(self))
    }
}

impl Answer for Refusal {
    fn answer(self) -> Answered {
        Answered(Outcome::Refused(self))
    }
}

/// A problem of the application's own, under its own code, which the
/// pipeline answers with the status its code is declared with.
#[cfg(feature = "problem")]
impl Answer for Problem {
    fn answer(self) -> Answered {
        Answered(Outcome::Problem(self))
    }
}

/// What can never be made answers nothing: an extractor that never refuses
/// says so with it.
impl Answer for Infallible {
    fn answer(self) -> Answered {
        match self {}
    }
}

impl Answer for StatusCode {
    fn answer(self) -> Answered {
        empty(self).answer()
    }
}

impl Answer for () {
    fn answer(self) -> Answered {
        StatusCode::NO_CONTENT.answer()
    }
}

impl Answer for String {
    fn answer(self) -> Answered {
        written(TEXT, self.into_bytes()).answer()
    }
}

impl Answer for &'static str {
    fn answer(self) -> Answered {
        written(TEXT, self.as_bytes().to_vec()).answer()
    }
}

impl Answer for Vec<u8> {
    fn answer(self) -> Answered {
        written(media::OCTET_STREAM, self).answer()
    }
}

impl<A: Answer> Answer for (StatusCode, A) {
    fn answer(self) -> Answered {
        let (status, inner) = self;
        let mut answered = inner.answer();
        if let Outcome::Response(response) = &mut answered.0 {
            *response.status_mut() = status;
        }
        answered
    }
}

impl<T: Answer, E: Answer> Answer for Result<T, E> {
    fn answer(self) -> Answered {
        match self {
            Ok(answer) => answer.answer(),
            Err(refused) => refused.answer(),
        }
    }
}

/// A response of `status` with no body.
pub(crate) fn empty(status: StatusCode) -> Response {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = status;
    response
}

/// A `200` of `body`, said to be `media`, which is a media type a header
/// holds as it is.
pub(crate) fn written(media: &'static str, body: Vec<u8>) -> Response {
    let mut response = Response::new(body);
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(media));
    response
}

/// `headers` varying by what `names` lists as well, in one `Vary` that names
/// each header once. One that is there and cannot be read may name anything,
/// so the answer then varies by everything.
pub(crate) fn vary_by(headers: &mut HeaderMap, names: &str) {
    let held = headers.get_all(VARY).iter();
    let held = held.map(|value| value.to_str().unwrap_or("*"));
    let listed = held.chain([names]).flat_map(|line| line.split(','));
    let merged =
        listed
            .map(str::trim)
            .filter(|name| is_token(name))
            .fold(String::new(), |merged, name| match name {
                "*" => name.to_owned(),
                name => coding::vary(Some(&merged), name),
            });
    let value = HeaderValue::from_str(&merged);
    if let Some(value) = value.ok().filter(|value| !value.is_empty()) {
        headers.insert(VARY, value);
    }
}

/// `response` with an `Allow` that names `methods`, where there are any,
/// as RFC 9110 §15.5.6 has a `405` name them.
pub(crate) fn allow(response: &mut Response, methods: &[Method]) {
    if methods.is_empty() {
        return;
    }
    let names: Vec<&str> = methods.iter().map(Method::as_str).collect();
    // A method is a token, which a header's value holds as it is.
    if let Ok(value) = HeaderValue::from_str(&names.join(", ")) {
        response.headers_mut().insert(ALLOW, value);
    }
}

#[cfg(test)]
mod tests;

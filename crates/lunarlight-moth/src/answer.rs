//! What a handler answers with, and what the application makes of it.

use std::convert::Infallible;
use std::fmt;

use http::header::{ALLOW, CONTENT_TYPE};
use http::{HeaderValue, Method, StatusCode};
use lunarlight_http::media;

use crate::refusal::Refusal;

/// A response, as the `http` crate holds one, with its whole body: what an
/// application answers a request with, and what a host sends.
pub type Response = http::Response<Vec<u8>>;

/// What a text is answered as.
const TEXT: &str = "text/plain; charset=utf-8";

/// What a handler answered: a response, or a refusal the application
/// writes as its own answer.
///
/// It is made by [`Answer::answer`], from whatever a handler returns.
pub struct Answered(pub(crate) Outcome);

/// What an [`Answered`] holds.
pub(crate) enum Outcome {
    /// A response, sent as it is.
    Response(Response),
    /// A refusal, which the application answers for.
    Refused(Refusal),
}

impl Answered {
    /// The response the answer is written as.
    pub(crate) fn into_response(self) -> Response {
        match self.0 {
            Outcome::Response(response) => response,
            Outcome::Refused(refusal) => {
                let mut response = empty(refusal.status());
                allow(&mut response, refusal.allowed());
                response
            }
        }
    }
}

/// Its status and what it is, and never a body: a response's may carry a
/// token it hands out.
impl fmt::Debug for Answered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Outcome::Response(response) => f
                .debug_struct("Answered")
                .field("status", &response.status())
                .finish_non_exhaustive(),
            Outcome::Refused(refusal) => f
                .debug_struct("Answered")
                .field("refusal", refusal)
                .finish_non_exhaustive(),
        }
    }
}

/// What a handler may return: anything it answers a request with.
///
/// A response is sent as it is. A text answers `200` as
/// `text/plain; charset=utf-8`, bytes answer `200` as
/// `application/octet-stream`, a status alone answers with no body, and
/// `()` answers `204`. A [`Refusal`] is answered as the application answers
/// its own, and a `Result` as whichever it holds, so a handler returns
/// `Result<T, Refusal>` and refuses with `?`. A status beside an answer,
/// `(StatusCode::CREATED, text)`, is the status of its response, and does
/// not change a refusal's.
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
fn written(media: &'static str, body: Vec<u8>) -> Response {
    let mut response = Response::new(body);
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(media));
    response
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

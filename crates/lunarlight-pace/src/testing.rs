//! What the tests of more than one module share.

use lunarlight_http::{Headers, Method, Response};
use lunarlight_testkit::exchange::response;
use lunarlight_testkit::{ScriptedHttp, StoppedClock, StoppedTimer};

/// Where the requests of the tests go.
pub(crate) const NOTES: &str = "https://api.example/notes";

/// An answer of `status`, with no headers and no body.
pub(crate) fn status(status: u16) -> Response {
    Response::new(status, Headers::new(), "")
}

/// An answer of `status` with `headers`, as they were received.
pub(crate) fn answered(status: u16, headers: &[(&str, &str)]) -> Response {
    response(status, headers, "")
}

/// A client that answers the notes with each of `statuses` in turn.
pub(crate) fn answering(statuses: &[u16]) -> ScriptedHttp {
    statuses
        .iter()
        .fold(ScriptedHttp::default(), |http, answer| {
            http.answering(Method::Get, NOTES, status(*answer))
        })
}

/// A clock at the epoch, and a timer whose waits move it.
pub(crate) fn time() -> (StoppedClock, StoppedTimer) {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    (clock, timer)
}

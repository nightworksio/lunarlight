//! What the tests of several flows share.

use lunarlight_http::{Flow, Headers, Request, Response, Step};
use serde_json::Value;

use crate::Error;

/// The URL a request is sent to, and its body read as JSON, which is the
/// same whatever order its keys are written in; `null` where it has none.
pub(crate) fn shown(request: &Request) -> (String, Value) {
    let body = match request.body.as_slice() {
        [] => Value::Null,
        body => serde_json::from_slice(body).unwrap(),
    };
    (request.url.expose().to_string(), body)
}

/// What `flow` finds once it is started and handed `answer`, where it then
/// asks for nothing more.
pub(crate) fn found<F: Flow<Error = Error>>(
    mut flow: F,
    answer: Response,
) -> Result<F::Output, Error> {
    flow.start();
    match flow.answer(answer)? {
        Step::Done(found) => Ok(found),
        Step::Send(request) => panic!("asked for {request}"),
    }
}

/// What `flow` finds once it is handed an answer of `status` with `body`
/// and no header.
pub(crate) fn answered<F: Flow<Error = Error>>(
    flow: F,
    status: u16,
    body: &str,
) -> Result<F::Output, Error> {
    found(flow, Response::new(status, Headers::new(), body))
}

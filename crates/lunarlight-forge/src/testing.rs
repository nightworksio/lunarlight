//! What the tests of several flows share.

use lunarlight_http::{Flow, Request, Response};
use lunarlight_testkit::exchange::{done, response};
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

/// The first request `flow` asks for.
pub(crate) fn first<F: Flow>(mut flow: F) -> Request {
    flow.start()
}

/// What `flow` finds once it is started and handed `answer`, where it then
/// asks for nothing more.
pub(crate) fn found<F: Flow<Error = Error>>(
    mut flow: F,
    answer: Response,
) -> Result<F::Output, Error> {
    flow.start();
    Ok(done(flow.answer(answer)?).expect("the flow asks for more"))
}

/// What `flow` finds once it is handed an answer of `status` with `body`
/// and no header.
pub(crate) fn answered<F: Flow<Error = Error>>(
    flow: F,
    status: u16,
    body: &str,
) -> Result<F::Output, Error> {
    found(flow, response(status, &[], body))
}

/// The method and the URL of each request `flow` asks for, each handed the
/// next of `answers`, a status and a body, and what it found.
pub(crate) fn asked<F: Flow<Error = Error>>(
    mut flow: F,
    answers: &[(u16, &str)],
) -> (Vec<String>, Result<F::Output, Error>) {
    let mut asked = vec![described(&flow.start())];
    for (status, body) in answers {
        match flow.answer(response(*status, &[], *body)) {
            Err(error) => return (asked, Err(error)),
            Ok(lunarlight_http::Step::Send(next)) => asked.push(described(&next)),
            Ok(lunarlight_http::Step::Done(found)) => return (asked, Ok(found)),
        }
    }
    panic!("the flow asks for more: {asked:?}");
}

/// A request's method and URL, as `GET https://…`.
fn described(request: &Request) -> String {
    format!(
        "{} {}",
        request.method.as_str(),
        request.url.expose().as_str()
    )
}

//! What the tests of several flows share.

use lunarlight_http::{Flow, Request, Response, Step};

use crate::error::{Error, Kind};
use crate::registry::{Limits, Registry};
use crate::session::Session;

/// A session that pulls `acme/app` from `https://registry.example`, read
/// within `limits`.
pub(crate) fn session(limits: Limits) -> Session {
    let registry = Registry::at("https://registry.example")
        .unwrap()
        .limits(limits);
    Session::pull(&registry, "acme/app").unwrap()
}

/// A page that lists `tags` of `acme/app`, as a registry answers it.
pub(crate) fn listing(tags: &[&str]) -> Vec<u8> {
    serde_json::json!({ "name": "acme/app", "tags": tags })
        .to_string()
        .into_bytes()
}

/// The request a flow's `step` sends: a test that calls it expects the
/// flow to ask for more.
pub(crate) fn sent<T>(step: Step<T>) -> Request {
    lunarlight_testkit::exchange::sent(step).expect("the flow is done")
}

/// The URL `request` asks for, in full.
pub(crate) fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

/// What `flow` finds, or the kind it fails with, after `answers`, and the
/// URL of every request it asked for.
pub(crate) fn driven<F: Flow<Error = Error>>(
    mut flow: F,
    answers: Vec<Response>,
) -> (Result<F::Output, Kind>, Vec<String>) {
    let mut asked = vec![url(&flow.start())];
    for response in answers {
        match flow.answer(response) {
            Ok(Step::Send(request)) => asked.push(url(&request)),
            Ok(Step::Done(found)) => return (Ok(found), asked),
            Err(error) => return (Err(error.reason()), asked),
        }
    }
    panic!("asked for more than was answered: {asked:?}");
}

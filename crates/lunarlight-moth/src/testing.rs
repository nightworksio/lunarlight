//! What the tests of every module share: an answer taken at once, the
//! kind of a problem document, and where the tests' application listens.

use std::task::Poll;

use http::Request;
use lunarlight_http::{HostName, Listening};
use lunarlight_port::poll_once;
use serde_json::Value;

use crate::{App, Hold, Response};

/// The answer of `app` to `request`, which everything it asks answers at
/// once: its handlers, its checks and its store.
pub(crate) fn answered<C: Send + Sync + 'static, K: Hold>(
    app: &App<C, K>,
    request: Request<Vec<u8>>,
) -> Response {
    let Poll::Ready(response) = poll_once(app.answer(request)) else {
        panic!("an application whose parts answer at once answers when first polled");
    };
    response
}

/// The kind of the problem document `response` holds.
pub(crate) fn kind(response: &Response) -> String {
    let document: Value = serde_json::from_slice(response.body()).unwrap();
    document["kind"].as_str().unwrap().to_owned()
}

/// Where the tests' application listens: `notes.example`, at 443, over
/// TLS.
pub(crate) fn listening() -> Listening {
    Listening::here(443)
        .encrypted()
        .named(HostName::new("notes.example").unwrap())
}

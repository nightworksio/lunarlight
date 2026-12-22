//! What the tests of every module share: an answer taken at once, a
//! request as an extractor reads one, the kind of a problem document, and
//! where the tests' application listens.

use std::sync::Arc;

use http::Request;
use http::header::CONTENT_TYPE;
use lunarlight_http::{HostName, Listening, PathTemplate};
use serde_json::Value;

use crate::incoming::Incoming;
use crate::log::{Logger, Logs};
use crate::pipeline::Limits;
use crate::{App, Hold, Response};

/// The answer of `app` to `request`, which everything it asks answers at
/// once: its handlers, its checks and its store.
pub(crate) fn answered<C: Send + Sync + 'static, K: Hold>(
    app: &App<C, K>,
    request: Request<Vec<u8>>,
) -> Response {
    lunarlight_testkit::answered(app.answer(request))
        .expect("an application whose parts answer at once answers when first polled")
}

/// A request said to be of each of `types`, with `body`, read within
/// `limits`.
pub(crate) fn incoming(types: &[&str], body: &[u8], limits: Limits) -> Incoming {
    let mut request = Request::post("/notes");
    for said in types {
        request = request.header(CONTENT_TYPE, *said);
    }
    let (parts, ()) = request.body(()).unwrap().into_parts();
    let template = Arc::new(PathTemplate::new("/notes").unwrap());
    let logger = Logger::new(Arc::new(Logs::new()), None);
    Incoming::new(parts, body.to_vec(), template, Vec::new(), logger, limits)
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

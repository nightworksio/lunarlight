//! What the tests of every module share: a request, an answer taken at
//! once, the response an answer is or is not, a request as an extractor
//! reads one, a header of a response, what something put beside one and what
//! reads it, an admission
//! that counts, the kind of a problem document, what follows a request for a
//! watch, and where the tests' application listens.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use http::header::{AsHeaderName, CONTENT_TYPE};
use http::request::Parts;
use http::{Request, StatusCode};
use lunarlight_http::{HostName, Listening, PathTemplate, ShownHeaders};
use serde_json::Value;

use crate::answer::{Answer, Outcome};
use crate::incoming::Incoming;
use crate::log::{Logger, Logs};
use crate::pipeline::Limits;
use crate::watch::{Ended, Watching};
use crate::{Admission, App, Hold, Need, Response, Runs, StartError, Wiring};

/// What follows one request or job for a test's watch, and writes down how it
/// ended.
pub(crate) struct Following(pub(crate) Arc<Mutex<Vec<String>>>);

impl Watching for Following {
    fn ended(self: Box<Self>, ended: &Ended<'_>) {
        self.0.lock().unwrap().push(format!("{ended:?}"));
    }
}

/// An admission that finds nothing, and counts what it is asked.
pub(crate) struct Counting(pub(crate) Arc<AtomicUsize>);

impl Admission for Counting {
    fn admit(&self, _: &mut Parts) -> impl Future<Output = ()> + Send {
        self.0.fetch_add(1, Ordering::SeqCst);
        std::future::ready(())
    }
}

/// A `GET` of `path` with no body.
pub(crate) fn get(path: &str) -> Request<Vec<u8>> {
    Request::get(path).body(Vec::new()).unwrap()
}

/// The answer of `app` to `request`, which everything it asks answers at
/// once: its handlers, its checks and its store.
pub(crate) fn answered<C: Send + Sync + 'static, K: Hold>(
    app: &App<C, K>,
    request: Request<Vec<u8>>,
) -> Response {
    lunarlight_testkit::answered(app.answer(request))
        .expect("an application whose parts answer at once answers when first polled")
}

/// What `app`, as it starts, refuses its routes for: each route and what
/// its handler takes that nothing gives, and none where it starts.
pub(crate) fn unwired<C: Send + Sync + 'static, K: Hold>(app: App<C, K>) -> Vec<String> {
    let started = lunarlight_testkit::answered(app.start(Runs::nothing()))
        .expect("an application whose steps answer at once starts when first polled");
    match started {
        Err(StartError::Unwired { unwired }) => unwired.iter().map(ToString::to_string).collect(),
        Err(
            StartError::Unrun { .. }
            | StartError::Unnamed { .. }
            | StartError::Unlistened { .. }
            | StartError::Failed { .. },
        )
        | Ok(_) => Vec::new(),
    }
}

/// The wiring of whatever reads what the tests' admission `A` finds.
pub(crate) fn reading<A: Admission + 'static>() -> Wiring {
    Wiring::of(Need::admission::<A>(
        "what is found",
        "the tests' admission",
    ))
}

/// The response `answer` is written as, where it is one: none where it
/// is a refusal, or, with the `problem` feature, a problem.
pub(crate) fn written(answer: impl Answer) -> Option<Response> {
    if let Outcome::Response(response) = answer.answer().0 {
        Some(response)
    } else {
        None
    }
}

/// The response `answer` is, which the test knows it to be one.
pub(crate) fn response(answer: impl Answer) -> Response {
    written(answer).expect("the answer is a response")
}

/// A request said to be of each of `types`, with `body`, read within
/// `limits`.
pub(crate) fn incoming(types: &[&str], body: &[u8], limits: Limits) -> Incoming {
    let mut request = Request::post("/notes");
    for said in types {
        request = request.header(CONTENT_TYPE, *said);
    }
    let (parts, ()) = request.body(()).unwrap().into_parts();
    let template = Some(Arc::new(PathTemplate::new("/notes").unwrap()));
    let logger = Logger::new(Arc::new(Logs::new()), None, None);
    let shown = Arc::new(ShownHeaders::STANDARD);
    let body = body.to_vec().into();
    Incoming::new(parts, body, template, Vec::new(), logger, limits, shown)
}

/// The value of the header `name` of `response`, where it is there.
pub(crate) fn header(response: &Response, name: impl AsHeaderName) -> Option<&str> {
    let value = response.headers().get(name)?;
    Some(value.to_str().unwrap())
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

/// The `T` that an admission or middleware of the tests put beside
/// `incoming`, or the `500` an extractor of theirs refuses with where none
/// did.
pub(crate) fn beside<T: Clone + Send + Sync + 'static>(
    incoming: &Incoming,
) -> Result<T, StatusCode> {
    let found = incoming.extensions().get::<T>().cloned();
    found.ok_or(StatusCode::INTERNAL_SERVER_ERROR)
}

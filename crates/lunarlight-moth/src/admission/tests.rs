use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use http::{Request, StatusCode};
use lunarlight_port::poll_once;

use super::*;
use crate::answer::Response;
use crate::extract::Extract;
use crate::incoming::Incoming;

/// Who a request was found to be sent by, as the tests' admission puts it
/// beside the request.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Sender(&'static str);

/// The tests' admission: the sender `name`, put beside each request, and
/// how many requests it admitted.
struct Named {
    name: &'static str,
    admitted: Arc<AtomicUsize>,
}

impl Admission for Named {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        self.admitted.fetch_add(1, Ordering::SeqCst);
        request.extensions.insert(Sender(self.name));
        std::future::ready(())
    }
}

/// Another admission, which puts beside a request how many senders were
/// put beside it before.
struct After;

impl Admission for After {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        let found = request.extensions.get::<Sender>().cloned();
        request.extensions.insert(usize::from(found.is_some()));
        std::future::ready(())
    }
}

impl<C> Extract<C> for Sender {
    type Refused = StatusCode;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        incoming
            .extensions()
            .get::<Self>()
            .cloned()
            .ok_or(StatusCode::UNAUTHORIZED)
    }
}

/// The answer of `app` to a `GET` of `path`.
fn answered<K: Hold>(app: &App<(), K>, path: &str) -> Response {
    let request = Request::get(path).body(Vec::<u8>::new()).unwrap();
    let Poll::Ready(response) = poll_once(app.answer(request)) else {
        panic!("the tests' handlers answer at once");
    };
    response
}

async fn sender(Sender(name): Sender) -> &'static str {
    name
}

#[test]
fn a_route_s_handler_reads_what_the_admission_put_beside_its_request() {
    let admitted = Arc::new(AtomicUsize::new(0));
    let app = App::new(())
        .admitting(Named {
            name: "ada",
            admitted: Arc::clone(&admitted),
        })
        .get("/me", sender)
        .unwrap();
    let response = answered(&app, "/me");
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.body(), b"ada");
    assert_eq!(admitted.load(Ordering::SeqCst), 1);
}

#[test]
fn an_extractor_refuses_a_request_nothing_admitted() {
    let app = App::new(()).get("/me", sender).unwrap();
    assert_eq!(answered(&app, "/me").status(), StatusCode::UNAUTHORIZED);
}

#[test]
fn a_request_no_route_answers_is_not_admitted() {
    let admitted = Arc::new(AtomicUsize::new(0));
    let app = App::new(())
        .admitting(Named {
            name: "ada",
            admitted: Arc::clone(&admitted),
        })
        .get("/me", sender)
        .unwrap();
    assert_eq!(answered(&app, "/elsewhere").status(), StatusCode::NOT_FOUND);
    let posted = Request::post("/me").body(Vec::<u8>::new()).unwrap();
    let Poll::Ready(refused) = poll_once(app.answer(posted)) else {
        panic!("a refusal answers at once");
    };
    assert_eq!(refused.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(admitted.load(Ordering::SeqCst), 0);
}

#[test]
fn an_admission_replaces_one_of_its_type_and_each_runs_in_turn() {
    let first = Arc::new(AtomicUsize::new(0));
    let second = Arc::new(AtomicUsize::new(0));
    let app = App::new(())
        .admitting(Named {
            name: "ada",
            admitted: Arc::clone(&first),
        })
        .admitting(After)
        .admitting(Named {
            name: "grace",
            admitted: Arc::clone(&second),
        })
        .get("/me", |Sender(name): Sender, incoming: Seen| async move {
            format!("{name} {}", incoming.0)
        })
        .unwrap();
    let response = answered(&app, "/me");
    assert_eq!(response.body(), b"grace 1");
    assert_eq!(first.load(Ordering::SeqCst), 0);
    assert_eq!(second.load(Ordering::SeqCst), 1);
}

/// How many senders the admission `After` found before it.
struct Seen(usize);

impl<C> Extract<C> for Seen {
    type Refused = StatusCode;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        incoming
            .extensions()
            .get::<usize>()
            .map(|seen| Self(*seen))
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)
    }
}

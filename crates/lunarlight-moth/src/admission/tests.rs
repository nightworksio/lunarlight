use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use http::{Method, Request, StatusCode};
use lunarlight_port::poll_once;

use super::*;
use crate::answer::Response;
use crate::extract::Extract;
use crate::group::Group;
use crate::ids::RequestId;
use crate::incoming::Incoming;
use crate::wiring::{Need, Wiring};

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

    fn wiring() -> Wiring {
        Wiring::of(Need::admission::<Named>("a sender", "`Named`"))
    }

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
fn a_request_is_admitted_only_where_something_it_reaches_reads_what_is_found() {
    let admitted = Arc::new(AtomicUsize::new(0));
    let sent = || <Sender as Extract<()>>::wiring();
    let read = Need::admission::<Named>("a sender", "`Named`");
    let app = App::new(())
        .admitting(Named {
            name: "ada",
            admitted: Arc::clone(&admitted),
        })
        .get("/public", || async {})
        .unwrap()
        .get("/after", |_: Seen| async {})
        .unwrap()
        .get("/me", sender)
        .unwrap()
        .mounted(
            Method::GET,
            "/perhaps",
            Wiring::where_given(read),
            || async {},
        )
        .unwrap()
        .group(Group::new("/in").wired(sent()), |inside| {
            inside.group("/deep", |deep| deep.get("", || async {}))
        })
        .unwrap()
        .fallback(|| async {})
        .unwrap()
        .connecting(sent());
    let counted = || admitted.swap(0, Ordering::SeqCst);
    for (path, times) in [
        ("/public", 0),
        ("/after", 0),
        ("/elsewhere", 0),
        ("/me", 1),
        ("/perhaps", 1),
        ("/in/deep", 1),
    ] {
        answered(&app, path);
        assert_eq!(counted(), times, "{path}");
    }
    // The check of a connection its host holds reads what the host said.
    let request = Request::get("/public").body(Vec::<u8>::new()).unwrap();
    let Poll::Ready(opened) = poll_once(app.answer_admitting(request, &ada_alone)) else {
        panic!("the tests' handlers answer at once");
    };
    assert_eq!(opened.status(), StatusCode::NO_CONTENT);
    assert_eq!(counted(), 1);
}

#[test]
fn a_connection_whose_host_names_nothing_it_reads_is_admitted_by_none() {
    let count = Arc::new(AtomicUsize::new(0));
    let app = App::new(()).admitting(Named {
        name: "ada",
        admitted: Arc::clone(&count),
    });
    let (carried, head) = admitted(&app, "https://notes.example");
    assert!(carried.is_ok());
    assert!(head.extensions.get::<Sender>().is_none());
    assert_eq!(count.load(Ordering::SeqCst), 0);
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

    fn wiring() -> Wiring {
        Wiring::of(Need::admission::<After>("what was found", "`After`"))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        incoming
            .extensions()
            .get::<usize>()
            .map(|seen| Self(*seen))
            .ok_or(StatusCode::INTERNAL_SERVER_ERROR)
    }
}

/// What `app` admits of a `GET` of `path` from `origin`, handed past its
/// router, and the request as it was admitted.
fn admitted(app: &App<()>, origin: &str) -> (Result<http::HeaderMap, Response>, Parts) {
    let request = Request::get("/rooms/lobby")
        .header("host", "notes.example")
        .header("origin", origin)
        .header("x-request-id", "ask-1")
        .body(())
        .unwrap();
    let (mut head, ()) = request.into_parts();
    let Poll::Ready(carried) = poll_once(app.admit(&mut head)) else {
        panic!("the tests' admissions answer at once");
    };
    (carried, head)
}

/// An application that listens at `notes.example` and admits `ada`.
fn guarded(admitted: &Arc<AtomicUsize>) -> App<()> {
    let listening = lunarlight_http::Listening::here(443)
        .encrypted()
        .named(lunarlight_http::HostName::new("notes.example").unwrap());
    let named = Named {
        name: "ada",
        admitted: Arc::clone(admitted),
    };
    let app = App::new(()).listening(listening).admitting(named);
    app.connecting(<Sender as Extract<()>>::wiring())
}

#[test]
fn a_request_handed_past_the_router_is_admitted_once_its_guards_let_it_past() {
    let count = Arc::new(AtomicUsize::new(0));
    let app = guarded(&count);
    let (carried, head) = admitted(&app, "https://notes.example");
    assert_eq!(carried.unwrap()["x-request-id"], "ask-1");
    assert_eq!(head.extensions.get::<Sender>(), Some(&Sender("ada")));
    assert_eq!(
        head.extensions.get::<RequestId>().map(RequestId::as_str),
        Some("ask-1")
    );
    let (refused, head) = admitted(&app, "https://evil.example");
    assert_eq!(refused.unwrap_err().status(), StatusCode::FORBIDDEN);
    assert!(head.extensions.get::<Sender>().is_none());
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn a_request_admitted_past_the_router_is_refused_as_any_refusal_is_answered() {
    let app = guarded(&Arc::new(AtomicUsize::new(0)));
    let (_, head) = admitted(&app, "https://notes.example");
    let refused = app.refuse(&head, crate::Refusal::NotFound);
    assert_eq!(refused.status(), StatusCode::NOT_FOUND);
    assert_eq!(refused.headers()["x-request-id"], "ask-1");
    assert_eq!(
        refused.headers()[http::header::CONTENT_TYPE],
        "application/problem+json"
    );
    let (unadmitted, ()) = Request::get("/rooms/lobby").body(()).unwrap().into_parts();
    let unnamed = app.refuse(&unadmitted, crate::Refusal::NotFound);
    assert!(!unnamed.headers().contains_key("x-request-id"));
}

/// The check of the tests' held connections: the sender `ada` alone.
fn ada_alone(head: &Parts) -> Result<(), crate::Refusal> {
    match head.extensions.get::<Sender>() {
        Some(Sender("ada")) => Ok(()),
        _ => Err(crate::Refusal::Unwritten),
    }
}

#[test]
fn a_held_connection_s_route_answers_once_its_check_lets_the_admitted_request_in() {
    let asked = |name: &'static str, path: &str| {
        let app = App::new(())
            .admitting(Named {
                name,
                admitted: Arc::new(AtomicUsize::new(0)),
            })
            .get("/rooms/private", sender)
            .unwrap();
        let request = Request::get(path).body(Vec::<u8>::new()).unwrap();
        let Poll::Ready(response) = poll_once(app.answer_admitting(request, &ada_alone)) else {
            panic!("the tests' handlers answer at once");
        };
        response
    };
    let let_in = asked("ada", "/rooms/private");
    assert_eq!(
        (let_in.status(), let_in.body().as_slice()),
        (StatusCode::OK, &b"ada"[..])
    );
    assert_eq!(
        asked("grace", "/rooms/private").status(),
        StatusCode::INTERNAL_SERVER_ERROR,
        "refused in the handler's place"
    );
    assert_eq!(asked("ada", "/elsewhere").status(), StatusCode::NOT_FOUND);
}

#[test]
fn an_application_says_which_admissions_it_holds() {
    let app = App::new(());
    assert!(!app.admits::<After>());
    let app = app.admitting(After);
    assert!(app.admits::<After>());
    assert!(!app.admits::<Named>());
}

mod grouped;

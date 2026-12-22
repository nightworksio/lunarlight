use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use http::header::CONTENT_TYPE;
use http::{Request, StatusCode};
use lunarlight_port::poll_once;

use super::*;
use crate::admission::Admission;
use crate::answer::Answer;
use crate::extract::Extract;
use crate::incoming::Incoming;
use crate::testing::{answered, kind, listening};
use crate::{Group, Limits, Refusal, Response};

/// The tenant a request is for, as the tests' middleware puts it beside
/// one.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Tenant(String);

impl<C> Extract<C> for Tenant {
    type Refused = StatusCode;

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        let found = incoming.extensions().get::<Self>().cloned();
        found.ok_or(StatusCode::INTERNAL_SERVER_ERROR)
    }
}

// The example of the guide's page on routing.
/// Middleware of the tests' application: a request names its tenant in
/// `x-tenant`, which is put beside it, or is answered `400`.
struct Tenants {
    asked: Arc<AtomicUsize>,
}

impl Before for Tenants {
    fn before(&self, request: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let named = request.headers.get("x-tenant");
        let tenant = named.and_then(|name| name.to_str().ok()).map(str::to_owned);
        std::future::ready(match tenant {
            Some(tenant) => {
                request.extensions.insert(Tenant(tenant));
                Ok(())
            }
            None => Err(StatusCode::BAD_REQUEST.answer()),
        })
    }
}

/// Middleware that answers every request as a teapot, where it is asked.
struct Teapot;

impl Before for Teapot {
    fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        std::future::ready(Err(StatusCode::IM_A_TEAPOT.answer()))
    }
}

/// Middleware that refuses every request as not found.
struct Hidden;

impl Before for Hidden {
    fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        std::future::ready(Err(Refusal::NotFound.answer()))
    }
}

/// Middleware that waits once before it lets a request past.
struct Slow;

impl Before for Slow {
    fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        let mut waited = false;
        std::future::poll_fn(move |context| {
            if waited {
                return Poll::Ready(Ok(()));
            }
            waited = true;
            context.waker().wake_by_ref();
            Poll::Pending
        })
    }
}

/// Who sent a request, as the tests' admission puts it beside one.
#[derive(Clone)]
struct Sender;

/// The tests' admission, and how many requests it admitted.
struct Admits(Arc<AtomicUsize>);

impl Admission for Admits {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        self.0.fetch_add(1, Ordering::SeqCst);
        request.extensions.insert(Sender);
        std::future::ready(())
    }
}

/// Middleware that lets past a request an admission put a sender beside,
/// and answers any other `401`.
struct Known;

impl Before for Known {
    fn before(&self, request: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        let known = request.extensions.get::<Sender>().is_some();
        std::future::ready(if known {
            Ok(())
        } else {
            Err(StatusCode::UNAUTHORIZED.answer())
        })
    }
}

async fn tenant(Tenant(name): Tenant) -> String {
    name
}

async fn home() -> &'static str {
    "home"
}

/// A request of `method` to `path` for the tenant `named`, where one is.
fn request(method: &str, path: &str, named: Option<&str>) -> Request<Vec<u8>> {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(named) = named {
        request = request.header("x-tenant", named);
    }
    request.body(Vec::new()).unwrap()
}

/// A count of the requests a middleware was asked of.
fn count() -> Arc<AtomicUsize> {
    Arc::new(AtomicUsize::new(0))
}

#[test]
fn a_handler_reads_what_the_middleware_put_beside_its_request() {
    let asked = count();
    let app = App::new(())
        .before(Tenants {
            asked: Arc::clone(&asked),
        })
        .get("/tenant", tenant)
        .unwrap();
    let response = answered(&app, request("GET", "/tenant", Some("acme")));
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.body(), b"acme");
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_request_the_middleware_answers_reaches_no_handler_and_nothing_after_it() {
    let (asked, later, ran) = (count(), count(), count());
    let counted = Arc::clone(&ran);
    let app = App::new(())
        .before(Tenants {
            asked: Arc::clone(&asked),
        })
        .before(Tenants {
            asked: Arc::clone(&later),
        })
        .get("/tenant", move || {
            counted.fetch_add(1, Ordering::SeqCst);
            async {}
        })
        .unwrap();
    let response = answered(&app, request("GET", "/tenant", None));
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert_eq!(later.load(Ordering::SeqCst), 0);
    assert_eq!(ran.load(Ordering::SeqCst), 0);
}

#[test]
fn each_middleware_is_asked_in_the_order_the_application_took_it() {
    let asked = count();
    let tenants = || Tenants {
        asked: Arc::clone(&asked),
    };
    let first = App::new(())
        .before(Teapot)
        .before(tenants())
        .get("/tenant", tenant)
        .unwrap();
    let teapot = answered(&first, request("GET", "/tenant", Some("acme")));
    assert_eq!(teapot.status(), StatusCode::IM_A_TEAPOT);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    let second = App::new(())
        .before(tenants())
        .before(Teapot)
        .get("/tenant", tenant)
        .unwrap();
    let teapot = answered(&second, request("GET", "/tenant", Some("acme")));
    assert_eq!(teapot.status(), StatusCode::IM_A_TEAPOT);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_refusal_the_middleware_answers_with_passes_the_pipeline_as_a_handler_s_does() {
    let app = App::new(())
        .before(Hidden)
        .get("/notes/{id}", home)
        .unwrap();
    let request = Request::get("/notes/7")
        .header("x-request-id", "ask-1")
        .body(Vec::new())
        .unwrap();
    let response = answered(&app, request);
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/problem+json");
    assert_eq!(response.headers()["x-request-id"], "ask-1");
    assert_eq!(kind(&response), "not_found");
    let head = Request::head("/notes/7").body(Vec::new()).unwrap();
    assert_eq!(answered(&app, head).body(), b"");
}

#[test]
fn the_answer_of_the_middleware_is_logged_under_its_route_s_template() {
    let (sent, received) = std::sync::mpsc::channel();
    let app = App::new(())
        .log(move |line: &crate::Line| {
            sent.send(line.to_string()).ok();
        })
        .before(Teapot)
        .get("/notes/{id}", home)
        .unwrap();
    let _answer = answered(&app, request("GET", "/notes/7", None));
    let lines: Vec<String> = received.try_iter().collect();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("GET /notes/{id} answered 418")),
        "{lines:?}"
    );
}

#[test]
fn a_request_no_route_answers_is_not_asked_of_the_middleware() {
    let asked = count();
    let app = App::new(())
        .before(Tenants {
            asked: Arc::clone(&asked),
        })
        .get("/tenant", tenant)
        .unwrap();
    let unrouted = answered(&app, request("GET", "/elsewhere", None));
    assert_eq!(unrouted.status(), StatusCode::NOT_FOUND);
    let unallowed = answered(&app, request("POST", "/tenant", None));
    assert_eq!(unallowed.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn the_middleware_takes_out_no_guard_of_the_application_s() {
    let asked = count();
    let app = App::new(())
        .listening(listening())
        .limits(Limits::new().body(4))
        .before(Tenants {
            asked: Arc::clone(&asked),
        })
        .before(Teapot)
        .post("/tenant", tenant)
        .unwrap();
    let post = |host: &str, body: &[u8]| {
        Request::post("/tenant")
            .header("host", host)
            .header("x-tenant", "acme")
            .body(body.to_vec())
            .unwrap()
    };
    let elsewhere = answered(&app, post("evil.example", b"1234"));
    assert_eq!(elsewhere.status(), StatusCode::MISDIRECTED_REQUEST);
    let long = answered(&app, post("notes.example", b"12345"));
    assert_eq!(long.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    let held = answered(&app, post("notes.example", b"1234"));
    assert_eq!(held.status(), StatusCode::IM_A_TEAPOT);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn the_middleware_is_asked_once_each_admission_ran_and_before_a_group_s_guard() {
    let admitted = count();
    let guarded = Group::new("/admin").guard(|request: &Parts| {
        // The guard is asked after the middleware: it reads the tenant.
        match request.extensions.get::<Tenant>() {
            Some(_) => Err(Refusal::CrossOrigin),
            None => Err(Refusal::Misdirected),
        }
    });
    let app = App::new(())
        .before(Known)
        .before(Tenants { asked: count() })
        .admitting(Admits(Arc::clone(&admitted)))
        .group(guarded, |admin| admin.get("/home", home))
        .unwrap();
    let nameless = answered(&app, request("GET", "/admin/home", None));
    assert_eq!(nameless.status(), StatusCode::BAD_REQUEST);
    let named = answered(&app, request("GET", "/admin/home", Some("acme")));
    assert_eq!(named.status(), StatusCode::FORBIDDEN);
    assert_eq!(admitted.load(Ordering::SeqCst), 2);
    let unadmitted = App::new(()).before(Known).get("/home", home).unwrap();
    let unknown = answered(&unadmitted, request("GET", "/home", None));
    assert_eq!(unknown.status(), StatusCode::UNAUTHORIZED);
}

/// The check of a connection the tests' host holds: nobody is let in.
fn refuses(_: &Parts) -> Result<(), Refusal> {
    Err(Refusal::CrossOrigin)
}

#[test]
fn the_middleware_is_asked_before_the_check_of_a_connection_its_host_holds() {
    let answer = |app: &App<()>| {
        let asked = app.answer_admitting(request("GET", "/home", None), &refuses);
        let Poll::Ready(response) = poll_once(asked) else {
            panic!("the tests' handlers answer at once");
        };
        response.status()
    };
    let app = App::new(()).before(Teapot).get("/home", home).unwrap();
    assert_eq!(answer(&app), StatusCode::IM_A_TEAPOT);
    let plain = App::new(()).get("/home", home).unwrap();
    assert_eq!(answer(&plain), StatusCode::FORBIDDEN);
}

#[test]
fn middleware_that_waits_is_waited_for() {
    let app = App::new(()).before(Slow).get("/home", home).unwrap();
    let mut answering = std::pin::pin!(app.answer(request("GET", "/home", None)));
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(answering.as_mut().poll(&mut context).is_pending());
    let Poll::Ready(response) = answering.as_mut().poll(&mut context) else {
        panic!("the middleware waits once");
    };
    assert_eq!(response.status(), StatusCode::OK);
}

/// What `app` admits of a `GET` of `/rooms/lobby` for the tenant `named`,
/// handed past its router, and the request as it was admitted.
fn admitted(app: &App<()>, named: Option<&str>) -> (Result<http::HeaderMap, Response>, Parts) {
    let mut asked = Request::get("/rooms/lobby")
        .header("origin", "https://app.example")
        .header("x-request-id", "ask-1");
    if let Some(named) = named {
        asked = asked.header("x-tenant", named);
    }
    let (mut head, ()) = asked.body(()).unwrap().into_parts();
    let Poll::Ready(carried) = poll_once(app.admit(&mut head)) else {
        panic!("the tests' middleware answers at once");
    };
    (carried, head)
}

#[test]
fn a_request_handed_past_the_router_is_asked_of_the_middleware_once_it_is_admitted() {
    let (asked, admissions) = (count(), count());
    let app = App::new(())
        .cors(crate::Cors::origins(["https://app.example"]).unwrap())
        .admitting(Admits(Arc::clone(&admissions)))
        .before(Known)
        .before(Tenants {
            asked: Arc::clone(&asked),
        });
    let (carried, head) = admitted(&app, Some("acme"));
    assert_eq!(carried.unwrap()["x-request-id"], "ask-1");
    assert_eq!(
        head.extensions.get::<Tenant>(),
        Some(&Tenant("acme".into()))
    );
    let (refused, head) = admitted(&app, None);
    let refused = refused.unwrap_err();
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    assert_eq!(refused.headers()["x-request-id"], "ask-1");
    assert_eq!(
        refused.headers()["access-control-allow-origin"],
        "https://app.example",
        "what the middleware answers says what the CORS says of it"
    );
    assert!(head.extensions.get::<Tenant>().is_none());
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    assert_eq!(admissions.load(Ordering::SeqCst), 2);
}

#[test]
fn a_function_is_middleware_that_lets_a_request_past_or_answers_it() {
    let app = App::new(())
        .before(before_fn(|request: &mut Parts| {
            if request.headers.contains_key("x-stop") {
                return Err(StatusCode::IM_A_TEAPOT.answer());
            }
            request.extensions.insert(Tenant("blue".to_owned()));
            Ok(())
        }))
        .get("/tenant", |tenant: Tenant| async move { tenant.0 })
        .unwrap();
    let past = answered(&app, Request::get("/tenant").body(Vec::new()).unwrap());
    assert_eq!(
        (past.status(), past.body().as_slice()),
        (StatusCode::OK, &b"blue"[..])
    );
    let stopped = Request::get("/tenant")
        .header("x-stop", "1")
        .body(Vec::new());
    assert_eq!(
        answered(&app, stopped.unwrap()).status(),
        StatusCode::IM_A_TEAPOT
    );
    assert_eq!(
        format!("{:?}", before_fn(|_: &mut Parts| Ok(()))),
        "BeforeFn { .. }"
    );
}

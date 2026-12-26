use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use http::header::ALLOW;
use http::request::Parts;
use http::{Method, Request, StatusCode};

use super::*;
use crate::extract::{Extract, Path};
use crate::incoming::Incoming;
use crate::log::{Line, kept};
use crate::refusal::Refusal;
use crate::testing::{answered, kind, listening, reading};
use crate::{Admission, Answer, Cors, Group, Limits, before_fn};

/// A request of `method` to `uri` with `body`.
fn request(method: Method, uri: &str, body: &[u8]) -> Request<Vec<u8>> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "notes.example")
        .body(body.to_vec())
        .unwrap()
}

/// What of `request` a handler that takes it whole is handed.
async fn told(request: Request<Vec<u8>>) -> String {
    let (parts, body) = request.into_parts();
    let host = parts.headers["host"].to_str().unwrap().to_owned();
    let body = String::from_utf8(body).unwrap();
    format!("{} {} {host} {body}", parts.method, parts.uri)
}

async fn hello() -> &'static str {
    "hello"
}

/// An application of a route, a route of a group and a fallback.
fn app() -> App<()> {
    App::new(())
        .get("/hello", hello)
        .unwrap()
        .group("/notes", |notes| notes.get("/{id}", hello))
        .unwrap()
        .fallback(told)
        .unwrap()
}

#[test]
fn a_path_no_route_matches_is_answered_whatever_its_method_and_as_it_was_written() {
    let app = app();
    for (method, uri) in [
        (Method::GET, "/"),
        (Method::POST, "/hello/there?to=me"),
        (Method::DELETE, "/notes/7/more"),
        (Method::PUT, "/files/../etc/%2e%2e/x%zz"),
        (Method::OPTIONS, "*"),
        (Method::from_bytes(b"BREW").unwrap(), "/pot"),
    ] {
        let answer = answered(&app, request(method.clone(), uri, b"sent"));
        assert_eq!(answer.status(), StatusCode::OK, "{uri}");
        let expected = format!("{method} {uri} notes.example sent");
        assert_eq!(answer.body(), expected.as_bytes());
    }
}

#[test]
fn a_path_a_route_matches_is_that_route_s_and_another_method_of_it_not_allowed() {
    let app = app();
    let routed = answered(&app, request(Method::GET, "/hello", b""));
    assert_eq!(routed.body(), b"hello");
    for uri in ["/hello", "/notes/7"] {
        let unallowed = answered(&app, request(Method::POST, uri, b""));
        assert_eq!(unallowed.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(unallowed.headers()[ALLOW], "GET, HEAD");
        assert_eq!(kind(&unallowed), "method_not_allowed");
    }
}

#[test]
fn the_answer_to_a_head_has_no_body() {
    let answer = answered(&app(), request(Method::HEAD, "/nowhere", b""));
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(answer.body(), b"");
}

/// An admission that counts what it is asked.
struct Counting(Arc<AtomicUsize>);

impl Admission for Counting {
    fn admit(&self, _: &mut Parts) -> impl Future<Output = ()> + Send {
        self.0.fetch_add(1, Ordering::SeqCst);
        std::future::ready(())
    }
}

/// What reads that a request was counted.
struct Counted;

impl Extract<()> for Counted {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        reading::<Counting>()
    }

    fn extract(_: &Incoming, _: &Arc<()>) -> Result<Self, Infallible> {
        Ok(Self)
    }
}

#[test]
fn a_request_passes_each_guard_each_admission_and_the_middleware_first() {
    let admitted = Arc::new(AtomicUsize::new(0));
    let ran = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&ran);
    let (lines, sink) = kept();
    let app = App::new(())
        .listening(listening())
        .limits(Limits::new().body(4))
        .cors(Cors::any())
        .admitting(Counting(Arc::clone(&admitted)))
        .before(before_fn(|request: &mut Parts| {
            if request.headers.contains_key("x-closed") {
                Err(StatusCode::GONE.answer())
            } else {
                Ok(())
            }
        }))
        .log(move |line: &Line| sink.write(line))
        .fallback(move |_: Counted| {
            counted.fetch_add(1, Ordering::SeqCst);
            async { "found" }
        })
        .unwrap();
    let mut elsewhere = request(Method::GET, "/x", b"");
    elsewhere
        .headers_mut()
        .insert("host", http::HeaderValue::from_static("attacker.example"));
    assert_eq!(kind(&answered(&app, elsewhere)), "misdirected");
    let long = answered(&app, request(Method::POST, "/x", b"12345"));
    assert_eq!(kind(&long), "too_large");
    let mut preflight = request(Method::OPTIONS, "/x", b"");
    for (name, value) in [
        ("origin", "https://app.example"),
        ("access-control-request-method", "GET"),
    ] {
        let value = http::HeaderValue::from_static(value);
        preflight.headers_mut().insert(name, value);
    }
    let preflight = answered(&app, preflight);
    assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
    assert_eq!(admitted.load(Ordering::SeqCst), 0);
    let mut closed = request(Method::GET, "/x/closed", b"");
    closed
        .headers_mut()
        .insert("x-closed", http::HeaderValue::from_static("1"));
    assert_eq!(answered(&app, closed).status(), StatusCode::GONE);
    assert_eq!(admitted.load(Ordering::SeqCst), 1);
    assert_eq!(ran.load(Ordering::SeqCst), 0);
    let found = answered(&app, request(Method::POST, "/x/found", b"1234"));
    assert_eq!(found.body(), b"found");
    assert_eq!(admitted.load(Ordering::SeqCst), 2);
    assert_eq!(ran.load(Ordering::SeqCst), 1);
    let said: Vec<String> = lines
        .lock()
        .unwrap()
        .iter()
        .map(|line| line.text().to_owned())
        .collect();
    let line = |text: &str| said.iter().any(|said| said == text);
    assert!(line("GET /x/closed answered 410"), "{said:?}");
    assert!(line("POST /x/found answered 200"), "{said:?}");
}

#[cfg(feature = "limit")]
#[test]
fn a_request_is_held_to_the_rate_limits_first() {
    use std::time::Duration;

    use lunarlight_store::{Limit, Limiter, Rate};
    use lunarlight_testkit::{FakeClock, FakeKv};

    use crate::{Fails, RateLimits};

    let limiter = Limiter::new(
        FakeKv::default(),
        FakeClock::default(),
        vec!["limits".to_owned()],
    );
    let one = Limit::new("all", Rate::every(Duration::from_secs(60)).burst(1));
    let limits =
        RateLimits::new(limiter).limit(one, Fails::Closed, |_: &Parts| Some("all".to_owned()));
    let app = app().rate_limits(limits);
    let first = answered(&app, request(Method::GET, "/one", b""));
    assert_eq!(first.status(), StatusCode::OK);
    let second = answered(&app, request(Method::GET, "/two", b""));
    assert_eq!(second.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[test]
fn it_has_no_parameter_and_refuses_as_a_route_does() {
    let app = App::new(())
        .fallback(|path: Path| async move { path.values().count().to_string() })
        .unwrap();
    let none = answered(&app, request(Method::GET, "/notes/7", b""));
    assert_eq!(none.body(), b"0");
    let app = App::new(())
        .fallback(|| async { Err::<(), _>(Refusal::NotFound) })
        .unwrap();
    let missing = answered(&app, request(Method::GET, "/notes/7", b""));
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert_eq!(kind(&missing), "not_found");
}

#[cfg(feature = "sse")]
#[test]
fn it_opens_no_connection_its_host_was_not_told_of() {
    let app = App::new(())
        .fallback(|stream: crate::EventStream| async move { stream.channel(4).1 })
        .unwrap();
    let refused = answered(&app, request(Method::GET, "/feed", b""));
    assert_eq!(kind(&refused), "unwired");
    assert_eq!(
        crate::testing::unwired(app),
        ["the fallback takes a stream of events, which `App::events` gives"]
    );
}

#[test]
fn an_application_has_one_fallback_and_none_inside_a_group() {
    assert!(!App::new(()).has_fallback());
    let app = app();
    assert!(app.has_fallback());
    assert_eq!(app.routes().count(), 2);
    assert_eq!(
        app.fallback(told).unwrap_err(),
        RouteError::FallbackRepeated
    );
    for group in [Group::new("/admin"), Group::new("")] {
        let grouped = App::new(()).group(group, |inside| inside.fallback(told));
        assert_eq!(grouped.unwrap_err(), RouteError::FallbackGrouped);
    }
    let after = App::new(())
        .group("/admin", |admin| admin.get("", hello))
        .and_then(|app| app.fallback(told));
    assert!(after.unwrap().has_fallback());
}

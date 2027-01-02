use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use http::header::{ACCESS_CONTROL_ALLOW_ORIGIN, VARY};
use http::request::Parts;
use http::{Method, Request, StatusCode};

use super::*;
use crate::log::kept;
use crate::testing::{answered, kind, listening};
use crate::{App, Cors, Hold, Limits, Response, before_fn};
use lunarlight_log::Line;

/// The head of a request of `method` for `/notes/7`, with `headers`.
fn head(method: Method, headers: &[(&str, &str)]) -> Request<()> {
    let mut request = Request::builder().method(method).uri("/notes/7");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(()).unwrap()
}

/// What `app` answers the request of `head`, whose body was not read as
/// `unread` says.
fn refused<C: Send + Sync + 'static, K: Hold>(
    app: &App<C, K>,
    head: Request<()>,
    unread: Unread,
) -> Response {
    lunarlight_testkit::answered(app.answer_unread(head, unread)).unwrap()
}

/// An application whose `POST` and `GET` of `/notes/{id}`, and whose
/// middleware, count in `ran` each request they are asked.
fn notes(ran: &Arc<AtomicUsize>) -> App<()> {
    let counted = || {
        let ran = Arc::clone(ran);
        move || {
            ran.fetch_add(1, Ordering::SeqCst);
            async { "notes" }
        }
    };
    let asked = Arc::clone(ran);
    App::new(())
        .before(before_fn(move |_: &mut Parts| {
            asked.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }))
        .get("/notes/{id}", counted())
        .unwrap()
        .post("/notes/{id}", counted())
        .unwrap()
}

#[test]
fn a_body_not_read_is_a_refusal_with_its_id_and_its_lines_and_reaches_no_handler() {
    let ran = Arc::new(AtomicUsize::new(0));
    let (lines, sink) = kept();
    let app = notes(&ran).log(move |line: &Line| sink.write(line));
    for (unread, status, said) in [(Unread::Late, 408, "late"), (Unread::Broken, 400, "broken")] {
        let answer = refused(&app, head(Method::POST, &[("x-request-id", "r-1")]), unread);
        assert_eq!(answer.status().as_u16(), status);
        assert_eq!(kind(&answer), said);
        assert_eq!(answer.headers()["x-request-id"], "r-1");
    }
    assert_eq!(ran.load(Ordering::SeqCst), 0);
    let written: Vec<String> = lines
        .lock()
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        written,
        [
            "info r-1 POST /notes/7 answered 408",
            "info r-1 refused as late: the body did not arrive in the time its host waits for one",
            "info r-1 POST /notes/7 answered 400",
            "info r-1 refused as broken: the body broke off before it was read whole",
        ]
    );
}

#[test]
fn the_refusal_of_a_head_has_no_body() {
    let app = notes(&Arc::default());
    let answer = refused(&app, head(Method::HEAD, &[]), Unread::Broken);
    assert_eq!(answer.status(), StatusCode::BAD_REQUEST);
    assert_eq!(answer.body(), b"");
}

#[test]
fn where_a_request_was_sent_and_how_long_it_says_it_is_are_looked_at_first() {
    let app = notes(&Arc::default())
        .listening(listening())
        .limits(Limits::new().body(4));
    let elsewhere = head(
        Method::POST,
        &[("host", "attacker.example"), ("content-length", "5")],
    );
    let answer = refused(&app, elsewhere, Unread::Late);
    assert_eq!(kind(&answer), "misdirected");
    let here = |length: &str| {
        let headers = [("host", "notes.example"), ("content-length", length)];
        head(Method::POST, &headers)
    };
    let answer = refused(&app, here("5"), Unread::Late);
    assert_eq!(kind(&answer), "too_large");
    let answer = refused(&app, here("4"), Unread::Late);
    assert_eq!(kind(&answer), "late");
}

#[test]
fn a_preflight_whose_body_was_not_read_is_refused_and_lets_nothing_in() {
    let app = notes(&Arc::default()).cors(Cors::origins(["https://app.example"]).unwrap());
    let preflight = || {
        head(
            Method::OPTIONS,
            &[
                ("origin", "https://app.example"),
                ("access-control-request-method", "POST"),
            ],
        )
    };
    let answer = refused(&app, preflight(), Unread::Broken);
    assert_eq!(answer.status(), StatusCode::BAD_REQUEST);
    assert_eq!(kind(&answer), "broken");
    assert!(!answer.headers().contains_key(ACCESS_CONTROL_ALLOW_ORIGIN));
    assert!(answer.headers().contains_key(VARY));
    let read = answered(&app, preflight().map(|()| Vec::new()));
    assert_eq!(read.status(), StatusCode::NO_CONTENT);
}

#[test]
fn a_page_let_in_may_read_the_refusal_of_its_unread_body() {
    let app = notes(&Arc::default()).cors(Cors::origins(["https://app.example"]).unwrap());
    let sent = head(Method::POST, &[("origin", "https://app.example")]);
    let answer = refused(&app, sent, Unread::Late);
    assert_eq!(answer.status(), StatusCode::REQUEST_TIMEOUT);
    assert_eq!(
        answer.headers()[ACCESS_CONTROL_ALLOW_ORIGIN],
        "https://app.example"
    );
}

#[cfg(feature = "limit")]
#[test]
fn a_body_not_read_is_refused_before_the_rate_limits_and_takes_nothing_from_them() {
    use std::time::Duration;

    use lunarlight_store::{Limit, Limiter, Rate};
    use lunarlight_testkit::{FakeKv, StoppedClock};

    use crate::{Fails, RateLimits};

    let limiter = Limiter::new(
        FakeKv::default(),
        StoppedClock::default(),
        vec!["limits".to_owned()],
    );
    let one = Limit::new("all", Rate::every(Duration::from_secs(60)).burst(1));
    let limits =
        RateLimits::new(limiter).limit(one, Fails::Closed, |_: &Parts| Some("all".to_owned()));
    let app = notes(&Arc::default()).rate_limits(limits);
    let read = || answered(&app, head(Method::POST, &[]).map(|()| Vec::new()));
    let unread = || refused(&app, head(Method::POST, &[]), Unread::Broken);
    assert_eq!(unread().status(), StatusCode::BAD_REQUEST);
    assert_eq!(read().status(), StatusCode::OK);
    assert_eq!(read().status(), StatusCode::TOO_MANY_REQUESTS);
    // A client past its limit learns no more by it than any other does.
    assert_eq!(unread().status(), StatusCode::BAD_REQUEST);
}

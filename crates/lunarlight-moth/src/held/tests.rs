//! Both kinds of connection, which an application holds alike.
#![cfg(all(feature = "sse", feature = "socket"))]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use http::header::{ACCESS_CONTROL_ALLOW_ORIGIN, CONTENT_TYPE};
use http::{Method, Request, StatusCode};
use lunarlight_port::poll_once;

use crate::testing::{answered, incoming, kind, listening};
use crate::{
    Answer, AnswerStream, App, Connection, Cors, Extract as _, Held, Limits, Response, Unheld,
    Wiring,
};

/// A request of `method` for `path`, sent to `notes.example`, with
/// `headers`.
fn request(method: Method, path: &str, headers: &[(&str, &str)]) -> Request<Vec<u8>> {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "notes.example");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(Vec::new()).unwrap()
}

/// The headers a browser opens a WebSocket with, as RFC 6455's example
/// does.
const HANDSHAKE: [(&str, &str); 4] = [
    ("upgrade", "websocket"),
    ("connection", "Upgrade"),
    ("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ=="),
    ("sec-websocket-version", "13"),
];

/// An application whose `/socket` upgrades to a WebSocket and whose
/// `/events` streams events, each counting how often it ran.
fn held(ran: &Arc<AtomicUsize>) -> App<(), Held> {
    let socket = {
        let ran = Arc::clone(ran);
        move |upgrade: crate::Upgrade| {
            ran.fetch_add(1, Ordering::SeqCst);
            async move { upgrade.on(|_| async {}) }
        }
    };
    let events = {
        let ran = Arc::clone(ran);
        move |stream: crate::EventStream| {
            ran.fetch_add(1, Ordering::SeqCst);
            async move { stream.channel(1).1 }
        }
    };
    App::new(())
        .get("/notes", || async { "notes" })
        .unwrap()
        .socket("/socket", socket)
        .unwrap()
        .events("/events", events)
        .unwrap()
}

#[test]
fn an_application_holds_a_connection_once_a_route_of_events_or_a_socket_is_added() {
    let unheld: App<(), Unheld> = App::new(()).get("/", || async { "" }).unwrap();
    let ran = Arc::new(AtomicUsize::new(0));
    let socket: App<(), Held> = unheld
        .socket("/socket", |upgrade: crate::Upgrade| async move {
            upgrade.on(|_| async {})
        })
        .unwrap();
    let both: App<(), Held> = socket
        .events("/events", |stream: crate::EventStream| async move {
            stream.channel(1).1
        })
        .unwrap();
    let routes: Vec<_> = both
        .routes()
        .map(|(method, template)| (method.clone(), template.as_str().to_owned()))
        .collect();
    assert_eq!(
        routes,
        [
            (Method::GET, "/".to_owned()),
            (Method::GET, "/socket".to_owned()),
            (Method::GET, "/events".to_owned()),
        ]
    );
    assert_eq!(ran.load(Ordering::SeqCst), 0);
}

#[test]
fn a_post_is_answered_with_a_stream_and_with_whatever_else_its_handler_gives() {
    let answers = |headers: http::HeaderMap, stream: crate::EventStream| async move {
        if headers.contains_key("x-stream") {
            stream.channel(1).1.answer()
        } else {
            "nothing to stream".answer()
        }
    };
    let app: App<(), Held> = App::new(())
        .streamed(Method::POST, "/ask", Wiring::nothing(), answers)
        .unwrap();
    let mut plain = answered(&app, request(Method::POST, "/ask", &[]));
    assert_eq!(plain.body(), b"nothing to stream");
    assert!(Connection::taken(&mut plain).is_none());
    let mut streamed = answered(&app, request(Method::POST, "/ask", &[("x-stream", "1")]));
    assert!(matches!(
        Connection::taken(&mut streamed),
        Some(Connection::Events(_))
    ));
    let gets = answered(&app, request(Method::GET, "/ask", &[]));
    assert_eq!(gets.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[test]
fn a_route_of_events_or_a_socket_is_one_more_of_its_template() {
    let ran = Arc::new(AtomicUsize::new(0));
    let repeated = held(&ran).socket("/events", |upgrade: crate::Upgrade| async move {
        upgrade.on(|_| async {})
    });
    assert!(matches!(repeated, Err(crate::RouteError::Repeated { .. })));
}

#[test]
fn a_connection_is_taken_out_of_its_answer_once() {
    let ran = Arc::new(AtomicUsize::new(0));
    let app = held(&ran);
    let mut upgraded = answered(&app, request(Method::GET, "/socket", &HANDSHAKE));
    assert_eq!(upgraded.status(), StatusCode::SWITCHING_PROTOCOLS);
    let taken = Connection::taken(&mut upgraded);
    assert_eq!(format!("{taken:?}"), "Some(Socket)");
    assert!(Connection::taken(&mut upgraded).is_none());
    let mut streamed = answered(&app, request(Method::GET, "/events", &[]));
    assert_eq!(streamed.status(), StatusCode::OK);
    let mut copy = Response::new(Vec::new());
    *copy.extensions_mut() = streamed.extensions().clone();
    assert_eq!(
        format!("{:?}", Connection::taken(&mut copy)),
        "Some(Events)"
    );
    assert!(
        Connection::taken(&mut streamed).is_none(),
        "a clone of an answer holds the one connection, which is taken once"
    );
    let asked = incoming(&[], b"", Limits::new());
    let (_writer, pieces) = AnswerStream::extract(&asked, &Arc::new(()))
        .unwrap()
        .channel(1);
    assert_eq!(format!("{:?}", Connection::Body(pieces)), "Body");
    let mut plain = answered(&app, request(Method::GET, "/notes", &[]));
    assert!(Connection::taken(&mut plain).is_none());
    assert_eq!(ran.load(Ordering::SeqCst), 2);
}

#[test]
fn a_head_holds_no_connection_its_get_would() {
    let ran = Arc::new(AtomicUsize::new(0));
    let mut head = answered(&held(&ran), request(Method::HEAD, "/events", &[]));
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(head.headers()[CONTENT_TYPE], "text/event-stream");
    assert!(Connection::taken(&mut head).is_none());
}

#[test]
fn a_socket_or_a_stream_opened_from_a_page_of_another_site_is_refused_before_its_handler() {
    let ran = Arc::new(AtomicUsize::new(0));
    let app = held(&ran).listening(listening());
    let foreign = ("origin", "https://evil.example");
    let mut headers = HANDSHAKE.to_vec();
    headers.push(foreign);
    let mut refused = answered(&app, request(Method::GET, "/socket", &headers));
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(kind(&refused), "cross_origin");
    assert!(Connection::taken(&mut refused).is_none());
    let mut refused = answered(&app, request(Method::GET, "/events", &[foreign]));
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert!(Connection::taken(&mut refused).is_none());
    assert_eq!(ran.load(Ordering::SeqCst), 0, "no handler ran");
    let mut own = HANDSHAKE.to_vec();
    own.push(("origin", "https://notes.example"));
    let mut upgraded = answered(&app, request(Method::GET, "/socket", &own));
    assert_eq!(upgraded.status(), StatusCode::SWITCHING_PROTOCOLS);
    assert!(Connection::taken(&mut upgraded).is_some());
}

#[test]
fn a_socket_asked_for_by_a_name_rebound_to_the_application_is_refused_before_its_handler() {
    let ran = Arc::new(AtomicUsize::new(0));
    let app = held(&ran).listening(listening());
    let mut request = request(Method::GET, "/socket", &HANDSHAKE);
    request
        .headers_mut()
        .insert("host", "rebound.example".parse().unwrap());
    let refused = answered(&app, request);
    assert_eq!(refused.status(), StatusCode::MISDIRECTED_REQUEST);
    assert_eq!(kind(&refused), "misdirected");
    assert_eq!(ran.load(Ordering::SeqCst), 0);
}

#[test]
fn a_page_a_cors_lets_in_opens_a_stream_and_may_read_it() {
    let ran = Arc::new(AtomicUsize::new(0));
    let cors = Cors::origins(["https://app.example"]).unwrap();
    let app = held(&ran).listening(listening()).cors(cors);
    let mut streamed = answered(
        &app,
        request(Method::GET, "/events", &[("origin", "https://app.example")]),
    );
    assert_eq!(streamed.status(), StatusCode::OK);
    assert_eq!(
        streamed.headers()[ACCESS_CONTROL_ALLOW_ORIGIN],
        "https://app.example"
    );
    assert!(Connection::taken(&mut streamed).is_some());
}

#[test]
fn a_connection_a_host_holds_past_the_router_is_held_to_the_guards_by_admit() {
    let ran = Arc::new(AtomicUsize::new(0));
    let cors = Cors::origins(["https://app.example"]).unwrap();
    let app = held(&ran).listening(listening()).cors(cors);
    let admitted = |method: Method, headers: &[(&str, &str)]| {
        let (mut parts, _) = request(method, "/rooms/lobby", headers).into_parts();
        let Poll::Ready(admitted) = poll_once(app.admit(&mut parts)) else {
            panic!("guards that ask no store answer at once");
        };
        admitted
    };
    let refused = admitted(Method::GET, &[("origin", "https://evil.example")]).unwrap_err();
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(kind(&refused), "cross_origin");
    assert!(refused.headers().contains_key("x-request-id"));
    let carried = admitted(
        Method::GET,
        &[("origin", "https://app.example"), ("x-request-id", "ask-1")],
    )
    .unwrap();
    assert_eq!(carried[ACCESS_CONTROL_ALLOW_ORIGIN], "https://app.example");
    assert_eq!(carried["x-request-id"], "ask-1");
    let preflight = admitted(
        Method::OPTIONS,
        &[
            ("origin", "https://app.example"),
            ("access-control-request-method", "GET"),
        ],
    );
    assert_eq!(
        preflight.unwrap_err().status(),
        StatusCode::NO_CONTENT,
        "a preflight is answered in the connection's place"
    );
    assert_eq!(ran.load(Ordering::SeqCst), 0);
}

/// The rate limits, which hold a socket's request as any other's.
#[cfg(feature = "limit")]
mod limits {
    use std::time::Duration;

    use lunarlight_store::{Limit, Limiter, Rate};
    use lunarlight_testkit::{FakeKv, StoppedClock};

    use super::*;
    use crate::{Fails, RateLimits};

    #[test]
    fn a_client_past_its_limit_opens_no_socket_and_reaches_no_handler() {
        let ran = Arc::new(AtomicUsize::new(0));
        let limiter = Limiter::new(
            Arc::new(FakeKv::default()),
            StoppedClock::default(),
            vec!["limits".to_owned()],
        );
        let once = Limit::new("sockets", Rate::every(Duration::from_secs(60)).burst(1));
        let limits =
            RateLimits::new(limiter).limit(once, Fails::Closed, |_: &http::request::Parts| {
                Some(String::new())
            });
        let app = held(&ran).rate_limits(limits);
        let mut upgraded = answered(&app, request(Method::GET, "/socket", &HANDSHAKE));
        assert_eq!(upgraded.status(), StatusCode::SWITCHING_PROTOCOLS);
        assert!(Connection::taken(&mut upgraded).is_some());
        let mut refused = answered(&app, request(Method::GET, "/socket", &HANDSHAKE));
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(kind(&refused), "rate_limited");
        assert!(Connection::taken(&mut refused).is_none());
        assert_eq!(ran.load(Ordering::SeqCst), 1);
    }
}

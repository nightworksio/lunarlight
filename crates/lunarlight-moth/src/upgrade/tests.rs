use std::collections::VecDeque;
use std::future::ready;
use std::sync::Mutex;
use std::task::Poll;

use http::{Request, StatusCode};
use lunarlight_http::HttpError;
use lunarlight_port::poll_once;
use lunarlight_secret::SecretText;
use lunarlight_socket::{Received, WebSocket};
use serde_json::Value;

use super::*;
use crate::{App, Held};

/// The answer of `app` to `request`, which its handlers answer at once.
fn answered<K: crate::Hold>(app: &App<(), K>, request: Request<Vec<u8>>) -> Response {
    let Poll::Ready(response) = poll_once(app.answer(request)) else {
        panic!("an application whose handlers answer at once answers when first polled");
    };
    response
}

/// A request of `method` for `/socket`, with `headers`.
fn asked(method: Method, headers: &[(&str, &str)]) -> Request<Vec<u8>> {
    let mut request = Request::builder().method(method).uri("/socket");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(Vec::new()).unwrap()
}

/// The headers of RFC 6455's own handshake, §1.3.
const HANDSHAKE: [(&str, &str); 4] = [
    ("upgrade", "websocket"),
    ("connection", "Upgrade"),
    ("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ=="),
    ("sec-websocket-version", "13"),
];

/// `HANDSHAKE` with the header `name` in place of its own, or without it
/// where `value` is `None`, and `more` after.
fn handshake<'a>(
    name: &str,
    value: Option<&'a str>,
    more: &[(&'a str, &'a str)],
) -> Vec<(&'a str, &'a str)> {
    let mut headers: Vec<(&str, &str)> = HANDSHAKE
        .iter()
        .filter(|(one, _)| *one != name)
        .copied()
        .collect();
    if let Some(value) = value {
        let name = HANDSHAKE
            .iter()
            .find(|(one, _)| *one == name)
            .map_or("x", |(one, _)| *one);
        headers.push((name, value));
    }
    headers.extend_from_slice(more);
    headers
}

/// The kind of the problem document `response` holds.
fn kind(response: &Response) -> String {
    let document: Value = serde_json::from_slice(response.body()).unwrap();
    document["kind"].as_str().unwrap().to_owned()
}

/// What the tests' sockets were sent, and what they were closed with.
type Noted = Arc<Mutex<Vec<String>>>;

/// A socket that hands over what it is given to receive, and notes what it
/// is sent.
struct Scripted {
    received: VecDeque<Received>,
    noted: Noted,
}

impl WebSocket for Scripted {
    fn send(&mut self, text: SecretText) -> impl Future<Output = Result<(), HttpError>> + Send {
        self.noted.lock().unwrap().push(text.expose().to_string());
        ready(Ok(()))
    }

    fn send_binary(
        &mut self,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<(), HttpError>> + Send {
        self.noted.lock().unwrap().push(format!("{bytes:?}"));
        ready(Ok(()))
    }

    fn receive(&mut self) -> impl Future<Output = Result<Received, HttpError>> + Send {
        ready(Ok(self
            .received
            .pop_front()
            .unwrap_or(Received::Closed(None))))
    }

    fn ping(&mut self) -> impl Future<Output = Result<bool, HttpError>> + Send {
        ready(Ok(false))
    }

    fn close(&mut self, code: u16) -> impl Future<Output = ()> + Send {
        self.noted.lock().unwrap().push(format!("close {code}"));
        ready(())
    }
}

/// An application whose `/socket` echoes each text it receives, and whose
/// upgrade `upgrade` changes.
fn echoing(upgrade: fn(Upgrade) -> Option<Upgrade>) -> App<(), Held> {
    App::new(())
        .socket("/socket", move |asked: Upgrade| async move {
            let Some(asked) = upgrade(asked) else {
                return Err(Refusal::Unupgraded);
            };
            Ok(asked.on(|mut socket| async move {
                while let Ok(Received::Text(text)) = socket.receive().await {
                    if socket.send(SecretText::plain(text)).await.is_err() {
                        return;
                    }
                }
                socket.close(close::DONE).await;
            }))
        })
        .unwrap()
}

/// The socket `response` upgraded to.
fn accepted(mut response: Response) -> Accepted {
    match Connection::taken(&mut response) {
        Some(Connection::Socket(accepted)) => accepted,
        other => panic!("no socket: {other:?}"),
    }
}

#[test]
fn a_handshake_is_answered_101_with_the_accept_rfc_6455_gives_its_key() {
    let response = answered(&echoing(Some), asked(Method::GET, &HANDSHAKE));
    assert_eq!(response.status(), StatusCode::SWITCHING_PROTOCOLS);
    let headers = response.headers();
    assert_eq!(
        headers[SEC_WEBSOCKET_ACCEPT],
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );
    assert_eq!(headers[UPGRADE], "websocket");
    assert_eq!(headers[CONNECTION], "upgrade");
    assert!(!headers.contains_key(SEC_WEBSOCKET_PROTOCOL));
    assert_eq!(response.body().len(), 0);
    let accepted = accepted(response);
    assert_eq!(accepted.most(), MOST_MESSAGE);
    assert_eq!(accepted.protocol(), None);
}

#[test]
fn the_work_is_run_over_the_socket_its_host_hands_it() {
    let response = answered(&echoing(Some), asked(Method::GET, &HANDSHAKE));
    let noted = Noted::default();
    let socket = Scripted {
        received: VecDeque::from([
            Received::Text("hello".to_owned()),
            Received::Text("again".to_owned()),
        ]),
        noted: Arc::clone(&noted),
    };
    let ran = poll_once(accepted(response).run(Box::new(socket)));
    assert_eq!(ran, Poll::Ready(()));
    assert_eq!(*noted.lock().unwrap(), ["hello", "again", "close 1000"]);
}

#[test]
fn a_request_that_asks_for_no_websocket_of_version_13_is_refused_426_with_what_to_ask() {
    let app = echoing(Some);
    for headers in [
        handshake("upgrade", None, &[]),
        handshake("upgrade", Some("h2c"), &[]),
        handshake("sec-websocket-version", None, &[]),
        handshake("sec-websocket-version", Some("8"), &[]),
        handshake(
            "sec-websocket-version",
            Some("13"),
            &[("sec-websocket-version", "13")],
        ),
    ] {
        let mut refused = answered(&app, asked(Method::GET, &headers));
        assert_eq!(
            refused.status(),
            StatusCode::UPGRADE_REQUIRED,
            "{headers:?}"
        );
        assert_eq!(kind(&refused), "unupgraded");
        assert_eq!(refused.headers()[UPGRADE], "websocket");
        assert_eq!(refused.headers()[SEC_WEBSOCKET_VERSION], "13");
        assert!(Connection::taken(&mut refused).is_none());
    }
    let head = answered(&app, asked(Method::HEAD, &HANDSHAKE));
    assert_eq!(head.status(), StatusCode::UPGRADE_REQUIRED);
}

#[test]
fn a_websocket_asked_for_with_a_handshake_rfc_6455_does_not_write_is_refused_400() {
    let app = echoing(Some);
    for headers in [
        handshake("connection", None, &[]),
        handshake("connection", Some("keep-alive"), &[]),
        handshake("sec-websocket-key", None, &[]),
        handshake("sec-websocket-key", Some("c2hvcnQ="), &[]),
        handshake("sec-websocket-key", Some("not base64 at all!!!!!=="), &[]),
        handshake(
            "sec-websocket-key",
            Some("dGhlIHNhbXBsZSBub25jZQ=="),
            &[("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")],
        ),
    ] {
        let refused = answered(&app, asked(Method::GET, &headers));
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST, "{headers:?}");
        assert_eq!(kind(&refused), "handshake");
    }
}

#[test]
fn the_upgrade_and_the_connection_are_read_as_lists_in_any_case() {
    let headers = handshake(
        "connection",
        Some("keep-alive, UPGRADE"),
        &[("upgrade", "WebSocket")],
    );
    let headers: Vec<_> = headers
        .into_iter()
        .filter(|header| *header != ("upgrade", "websocket"))
        .collect();
    let response = answered(&echoing(Some), asked(Method::GET, &headers));
    assert_eq!(response.status(), StatusCode::SWITCHING_PROTOCOLS);
}

#[test]
fn a_sub_protocol_is_answered_only_where_the_client_offered_it() {
    let offering = handshake(
        "x",
        None,
        &[
            ("sec-websocket-protocol", "chat.v2, chat.v1"),
            ("sec-websocket-protocol", "not a token"),
        ],
    );
    let speaking = echoing(|upgrade| {
        assert_eq!(
            upgrade.offered().collect::<Vec<_>>(),
            ["chat.v2", "chat.v1"]
        );
        let upgrade = upgrade.speaking(&["chat.v1", "chat.v3"]);
        assert_eq!(upgrade.chosen(), Some("chat.v1"));
        Some(upgrade)
    });
    let response = answered(&speaking, asked(Method::GET, &offering));
    assert_eq!(response.headers()[SEC_WEBSOCKET_PROTOCOL], "chat.v1");
    assert_eq!(accepted(response).protocol(), Some("chat.v1"));
    let preferred = echoing(|upgrade| Some(upgrade.speaking(&["chat.v1", "chat.v2"])));
    let response = answered(&preferred, asked(Method::GET, &offering));
    assert_eq!(
        response.headers()[SEC_WEBSOCKET_PROTOCOL],
        "chat.v2",
        "the client's preference is kept"
    );
    let unoffered = echoing(|upgrade| Some(upgrade.speaking(&["chat.v3"])));
    let response = answered(&unoffered, asked(Method::GET, &offering));
    assert_eq!(response.status(), StatusCode::SWITCHING_PROTOCOLS);
    assert!(!response.headers().contains_key(SEC_WEBSOCKET_PROTOCOL));
    let strict = echoing(|upgrade| {
        let upgrade = upgrade.speaking(&["chat.v3"]);
        upgrade.chosen().is_some().then_some(upgrade)
    });
    let refused = answered(&strict, asked(Method::GET, &offering));
    assert_eq!(refused.status(), StatusCode::UPGRADE_REQUIRED);
}

#[test]
fn a_socket_reads_messages_as_long_as_its_handler_allows() {
    let shorter = echoing(|upgrade| Some(upgrade.at_most(64)));
    let response = answered(&shorter, asked(Method::GET, &HANDSHAKE));
    assert_eq!(accepted(response).most(), 64);
}

#[test]
fn a_socket_asked_for_on_a_route_that_holds_none_is_the_application_s_fault() {
    let app = App::new(())
        .get("/socket", |upgrade: Upgrade| async move {
            upgrade.on(|_| async {})
        })
        .unwrap();
    let mut refused = answered(&app, asked(Method::GET, &HANDSHAKE));
    assert_eq!(refused.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(kind(&refused), "unheld");
    assert!(Connection::taken(&mut refused).is_none());
}

#[test]
fn an_upgrade_shows_its_protocols_and_nothing_of_its_key() {
    let response = answered(&echoing(Some), asked(Method::GET, &HANDSHAKE));
    let accepted = accepted(response);
    assert_eq!(
        format!("{accepted:?}"),
        "Accepted { most: 1048576, protocol: None, .. }"
    );
    let app = App::new(())
        .socket("/socket", move |upgrade: Upgrade| {
            let text = format!("{upgrade:?}");
            assert!(!text.contains("s3pPLM"), "{text}");
            async move { upgrade.on(|_| async {}) }
        })
        .unwrap();
    let response = answered(&app, asked(Method::GET, &HANDSHAKE));
    assert_eq!(response.status(), StatusCode::SWITCHING_PROTOCOLS);
}

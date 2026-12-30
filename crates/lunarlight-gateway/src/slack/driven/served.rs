//! A driven Slack session served to a handler, over scripted sockets and
//! requests on fake time.

use std::sync::Mutex;

use lunarlight_http::{Headers, Method, Response, UnansweredKind};
use lunarlight_secret::Secret;
use lunarlight_socket::Received;
use lunarlight_testkit::{
    FakeClock, FakeRandom, FakeTimer, ScriptedHttp, ScriptedWebSocket, ScriptedWebSockets,
};

use super::*;
use crate::driven::testing::Held;
use crate::error::Reason;
use crate::slack::Settings;

const OPEN: &str = "https://slack.com/api/apps.connections.open";
const ADDRESS: &str = "wss://wss-primary.slack.com/link/?ticket=t-1&app_id=A1";
const HELLO: &str = r#"{"type":"hello","num_connections":1}"#;
const ENVELOPE: &str = r#"{"envelope_id":"e-1","type":"events_api","payload":{"event":{}}}"#;
const COMMAND: &str =
    r#"{"envelope_id":"e-2","type":"slash_commands","payload":{},"accepts_response_payload":true}"#;

fn text(frame: &str) -> Received {
    Received::Text(frame.to_owned())
}

fn opening() -> ScriptedHttp {
    let body = format!(r#"{{"ok": true, "url": "{ADDRESS}"}}"#);
    let answer = Response::new(200, Headers::new(), body);
    ScriptedHttp::default().answering(Method::Post, OPEN, answer)
}

type Under<'a> =
    Driven<FakeRandom, &'a ScriptedWebSockets, &'a ScriptedHttp, &'a FakeClock, &'a FakeTimer>;

fn carried<'a>(
    held: &'a Held,
    sockets: &'a ScriptedWebSockets,
    http: &'a ScriptedHttp,
) -> Under<'a> {
    let token = Secret::new("app-level-token".to_owned());
    let session = Session::new(token, Settings::new(), FakeRandom::of([]));
    Driven::new(session.unwrap(), sockets, http, &held.clock, &held.timer)
}

/// An app that writes down what it is handed, answers a slash command with
/// a reply, and stops on the envelope `stop`, or where an event's name is
/// `stop`.
struct Noted {
    stop: &'static str,
    seen: Mutex<Vec<String>>,
}

impl Noted {
    fn stopping_on(stop: &'static str) -> Self {
        let seen = Mutex::new(Vec::new());
        Self { stop, seen }
    }

    fn note(&self, what: String) -> Flow {
        let stop = what == self.stop;
        self.seen.lock().unwrap().push(what);
        if stop { Flow::Stop } else { Flow::On }
    }

    fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

impl Handler for Noted {
    fn envelope(&self, envelope: Envelope) -> impl Future<Output = Acknowledged> + Send {
        std::future::ready({
            let flow = self.note(envelope.id().to_owned());
            let answered = Acknowledged::new().then(flow);
            match envelope.kind() {
                "slash_commands" => answered.payload(r#"{"text":"Done"}"#),
                _ => answered,
            }
        })
    }

    fn hello(&self, connections: Option<u64>) -> impl Future<Output = Flow> + Send {
        std::future::ready(self.note(format!("hello {connections:?}")))
    }

    fn lost(
        &self,
        link: Option<Link>,
        cause: &Lost,
        wait: Duration,
    ) -> impl Future<Output = Flow> + Send {
        std::future::ready({
            let link = link.map(Link::get);
            self.note(format!(
                "lost {link:?} {} {}s",
                cause.kind(),
                wait.as_secs()
            ))
        })
    }

    fn unreadable(&self, error: &Error) -> impl Future<Output = Flow> + Send {
        std::future::ready(self.note(format!("unreadable {:?}", error.reason())))
    }

    fn unacknowledged(&self, error: &Error) -> impl Future<Output = Flow> + Send {
        std::future::ready(self.note(format!("unacknowledged {:?}", error.reason())))
    }
}

#[test]
fn each_envelope_is_handed_over_and_acknowledged_as_the_app_answers_it() {
    let held = Held::new();
    let http = opening();
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(Received::Binary(vec![1]))
        .receives(text(ENVELOPE))
        .expects(r#"{"envelope_id":"e-1"}"#)
        .receives(text(COMMAND))
        .expects(r#"{"envelope_id":"e-2","payload":{"text":"Done"}}"#);
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let mut driven = carried(&held, &sockets, &http);
    let app = Noted::stopping_on("e-2");
    assert_eq!(held.ran(driven.serve(&app)), Ok(()));
    let seen = app.seen();
    assert_eq!(seen[0], "hello Some(1)");
    assert!(seen[1].starts_with("unreadable "), "{seen:?}");
    assert_eq!(seen[2..], ["e-1", "e-2"]);
    assert_eq!(held.seconds(), 0);
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn an_address_not_had_is_handed_over_and_served_on_from_unless_the_app_stops() {
    let held = Held::new();
    let http = ScriptedHttp::default().unreached(Method::Post, OPEN);
    let sockets = ScriptedWebSockets::default();
    let mut driven = carried(&held, &sockets, &http);
    let app = Noted::stopping_on("lost None unanswered 1s");
    // A reference to a handler is one, and hands each event on.
    let lent = &app;
    assert_eq!(held.ran(driven.serve::<&Noted>(&lent)), Ok(()));
    assert_eq!(app.seen(), ["lost None unanswered 1s"]);
    assert_eq!(sockets.opened(), []);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn an_acknowledgement_not_sent_is_handed_over_and_the_app_may_stop_on_it() {
    let held = Held::new();
    let http = opening();
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(text(ENVELOPE))
        .breaks(UnansweredKind::Broken);
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let mut driven = carried(&held, &sockets, &http);
    let app = Noted::stopping_on("unacknowledged NotReady");
    let lent = &app;
    assert_eq!(held.ran(driven.serve::<&Noted>(&lent)), Ok(()));
    assert_eq!(app.seen()[1..], ["e-1", "unacknowledged NotReady"]);
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_session_that_stops_ends_the_serving() {
    let held = Held::new();
    let body = r#"{"ok": false, "error": "invalid_auth"}"#;
    let refused = Response::new(200, Headers::new(), body);
    let http = ScriptedHttp::default().answering(Method::Post, OPEN, refused);
    let sockets = ScriptedWebSockets::default();
    let mut driven = carried(&held, &sockets, &http);
    let app = Noted::stopping_on("nothing");
    let stopped = held.ran(driven.serve(&app)).unwrap_err();
    assert_eq!(stopped.reason(), Reason::Refused);
    assert_eq!(app.seen(), Vec::<String>::new());
    // Served again, it answers the stop at once.
    assert_eq!(held.ran(driven.serve(&app)), Err(stopped));
    assert_eq!(http.finish(), Ok(()));
}

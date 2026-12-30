//! Slack's side of a session, scripted, and an app that keeps what its
//! session hands it.

use std::fmt;
use std::future::ready;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_gateway::slack::{Acknowledged, Envelope, Event, Handler, Link};
use lunarlight_gateway::{Error, Flow, Lost};
use lunarlight_http::{Headers, Method, Response};

use super::Keeping;
use crate::ScriptedHttp;
use crate::held::Held;

/// Where an app asks Slack for a connection.
pub const OPEN: &str = "https://slack.com/api/apps.connections.open";
/// The connection Slack hands out.
pub const ADDRESS: &str = "wss://wss-primary.slack.com/link/?ticket=t-1&app_id=A1";

/// Slack, answering the one request for a connection with
/// [`ADDRESS`].
#[must_use]
pub fn opening() -> ScriptedHttp {
    let body = format!(r#"{{"ok": true, "url": "{ADDRESS}"}}"#);
    let answer = Response::new(200, Headers::new(), body);
    ScriptedHttp::default().answering(Method::Post, OPEN, answer)
}

/// An app that keeps each event its session hands it, in order, and each
/// acknowledgement that was not sent, and stops the session on the first
/// event it was told to stop on. Each envelope is acknowledged with the
/// payload it was told to answer with, where it was told one. Its clones
/// are one app.
///
/// A greeting, an envelope, a lost connection and a frame that was not
/// read are each kept as the [`Event`] a session's `next` answers with.
#[derive(Clone)]
pub struct FakeSlackApp {
    kept: Keeping<Event>,
    payload: Option<String>,
    unacknowledged: Arc<Held<Vec<Error>>>,
}

impl FakeSlackApp {
    /// An app that serves on after every event, and acknowledges each
    /// envelope with no payload.
    #[must_use]
    pub fn new() -> Self {
        Self::stopping_on(|_| false)
    }

    /// An app that stops its session on the first event `stop` answers yes
    /// of.
    #[must_use]
    pub fn stopping_on(stop: impl Fn(&Event) -> bool + Send + Sync + 'static) -> Self {
        Self {
            kept: Keeping::new(stop),
            payload: None,
            unacknowledged: Arc::default(),
        }
    }

    /// The same app, acknowledging each envelope with `payload`, a JSON
    /// value, as a slash command is answered.
    #[must_use]
    pub fn answering(self, payload: impl Into<String>) -> Self {
        Self {
            payload: Some(payload.into()),
            ..self
        }
    }

    /// Each event it was handed, in the order it was.
    #[must_use]
    pub fn seen(&self) -> Vec<Event> {
        self.kept.seen()
    }

    /// Why each acknowledgement that was not sent was not, in order.
    #[must_use]
    pub fn unacknowledged(&self) -> Vec<Error> {
        self.unacknowledged.lock().clone()
    }
}

impl Default for FakeSlackApp {
    fn default() -> Self {
        Self::new()
    }
}

/// How many events it was handed: an envelope carries what a person wrote.
impl fmt::Debug for FakeSlackApp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeSlackApp")
            .field("seen", &self.kept.count())
            .finish_non_exhaustive()
    }
}

impl Handler for FakeSlackApp {
    fn envelope(&self, envelope: Envelope) -> impl Future<Output = Acknowledged> + Send {
        let flow = self.kept.keep(Event::Envelope(envelope));
        let acknowledged = Acknowledged::new().then(flow);
        ready(match &self.payload {
            Some(payload) => acknowledged.payload(payload.clone()),
            None => acknowledged,
        })
    }

    fn hello(&self, connections: Option<u64>) -> impl Future<Output = Flow> + Send {
        self.kept.handed(Event::Hello { connections })
    }

    fn lost(
        &self,
        link: Option<Link>,
        cause: &Lost,
        wait: Duration,
    ) -> impl Future<Output = Flow> + Send {
        let cause = cause.clone();
        self.kept.handed(Event::Lost { link, cause, wait })
    }

    fn unreadable(&self, error: &Error) -> impl Future<Output = Flow> + Send {
        self.kept.handed(Event::Unreadable(error.clone()))
    }

    fn unacknowledged(&self, error: &Error) -> impl Future<Output = Flow> + Send {
        self.unacknowledged.lock().push(error.clone());
        ready(Flow::On)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_gateway::slack::{Driven, Session, Settings};
    use lunarlight_http::UnansweredKind;
    use lunarlight_secret::Secret;
    use lunarlight_socket::Received;

    use super::*;
    use crate::{FakeRandom, ScriptedWebSocket, ScriptedWebSockets, StoppedClock, StoppedTimer};

    const HELLO: &str = r#"{"type":"hello","num_connections":1}"#;
    const ENVELOPE: &str = r#"{"envelope_id":"e-1","type":"events_api","payload":{"event":{}}}"#;

    fn text(frame: &str) -> Received {
        Received::Text(frame.to_owned())
    }

    /// What `app` makes of a session over `sockets`: how each event it was
    /// handed was, by the envelope's id or the greeting's count.
    fn served(app: &FakeSlackApp, sockets: &ScriptedWebSockets) -> Vec<String> {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let http = opening();
        let token = Secret::new("app-level-token".to_owned());
        let session = Session::new(token, Settings::new(), FakeRandom::of([])).unwrap();
        let mut driven = Driven::new(session, sockets, &http, &clock, &timer);
        assert_eq!(timer.ran(driven.serve(app)).unwrap(), Ok(()));
        assert_eq!(http.finish(), Ok(()));
        let told = |event: Event| match event {
            Event::Hello { connections } => format!("hello {connections:?}"),
            Event::Envelope(envelope) => envelope.id().to_owned(),
            other => format!("{other:?}"),
        };
        app.seen().into_iter().map(told).collect()
    }

    #[test]
    fn an_app_keeps_what_it_is_handed_and_answers_and_stops_as_it_was_told() {
        let socket = ScriptedWebSocket::default()
            .receives(text(HELLO))
            .receives(Received::Binary(vec![1]))
            .receives(text(ENVELOPE))
            .expects(r#"{"envelope_id":"e-1","payload":{"text":"Done"}}"#);
        let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
        let app = FakeSlackApp::stopping_on(|event| matches!(event, Event::Envelope(_)))
            .answering(r#"{"text":"Done"}"#);
        let seen = served(&app, &sockets);
        assert_eq!(seen[0], "hello Some(1)");
        assert!(seen[1].starts_with("Unreadable("), "{seen:?}");
        assert_eq!(seen[2..], ["e-1"]);
        assert_eq!(app.unacknowledged(), []);
        assert_eq!(sockets.finish(), Ok(()));
        assert_eq!(format!("{app:?}"), "FakeSlackApp { seen: 3, .. }");
    }

    #[test]
    fn an_app_keeps_an_acknowledgement_not_sent_and_serves_on_from_it() {
        let socket = ScriptedWebSocket::default()
            .receives(text(HELLO))
            .receives(text(ENVELOPE))
            .breaks(UnansweredKind::Broken);
        let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
        // The socket broke off, so the session is lost, and the app stops
        // there.
        let app = FakeSlackApp::stopping_on(|event| matches!(event, Event::Lost { .. }));
        let seen = served(&app, &sockets);
        assert_eq!(seen[..2], ["hello Some(1)", "e-1"]);
        assert!(seen[2].starts_with("Lost {"), "{seen:?}");
        let unacknowledged = app.unacknowledged();
        assert_eq!(unacknowledged.len(), 1, "{unacknowledged:?}");
        assert_eq!(sockets.finish(), Ok(()));
        // An app told nothing to stop on serves on.
        let event = app.seen().pop().unwrap();
        let serving = FakeSlackApp::default();
        assert_eq!(serving.kept.keep(event), Flow::On);
        assert_eq!(serving.seen().len(), 1);
    }
}

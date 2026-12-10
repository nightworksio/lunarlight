use std::future::Future;

use lunarlight_http::{Headers, Method, Response, UnansweredKind};
use lunarlight_port::{Raced, first};
use lunarlight_secret::Secret;
use lunarlight_testkit::{
    FakeClock, FakeRandom, FakeTimer, ScriptedHttp, ScriptedWebSocket, ScriptedWebSockets,
};

use super::*;
use crate::slack::Settings;

const SECOND: Duration = Duration::from_secs(1);
const OPEN: &str = "https://slack.com/api/apps.connections.open";
const ADDRESS: &str = "wss://wss-primary.slack.com/link/?ticket=t-1&app_id=A1";
const NEXT: &str = "wss://wss-primary.slack.com/link/?ticket=t-2&app_id=A1";
const OPENED: &str = "open wss://wss-primary.slack.com/link/?[REDACTED]";
const HELLO: &str = r#"{"type":"hello","num_connections":1}"#;
const LASTING: &str =
    r#"{"type":"hello","num_connections":2,"debug_info":{"approximate_connection_time":3600}}"#;
const ENVELOPE: &str = r#"{"envelope_id":"e-1","type":"events_api","payload":{"event":{}}}"#;

fn text(frame: &str) -> Received {
    Received::Text(frame.to_owned())
}

fn answer(url: &str) -> Response {
    let body = format!(r#"{{"ok": true, "url": "{url}"}}"#);
    Response::new(200, Headers::new(), body)
}

fn opening(http: ScriptedHttp, url: &str) -> ScriptedHttp {
    http.answering(Method::Post, OPEN, answer(url))
}

struct Held {
    clock: FakeClock,
    timer: FakeTimer,
}

type Under<'a> =
    Driven<FakeRandom, &'a ScriptedWebSockets, &'a ScriptedHttp, &'a FakeClock, &'a FakeTimer>;

impl Held {
    fn new() -> Self {
        let clock = FakeClock::default();
        let timer = FakeTimer::new(&clock);
        Self { clock, timer }
    }

    fn driven<'a>(&'a self, sockets: &'a ScriptedWebSockets, http: &'a ScriptedHttp) -> Under<'a> {
        let session = Session::new(
            Secret::new("app-level-token".to_owned()),
            Settings::new(),
            FakeRandom::of([]),
        );
        Driven::new(session, sockets, http, &self.clock, &self.timer)
    }

    /// What `work` answers, where it does within `at` of now.
    fn within<F: Future>(&self, work: F, at: Duration) -> Option<F::Output> {
        match self.timer.ran(first(work, self.timer.sleep(at))).unwrap() {
            Raced::One(answer) => Some(answer),
            Raced::Other(()) => None,
        }
    }

    /// What `work` answers, within a day of fake time: a session that asks
    /// again for ever would otherwise hold the test.
    fn ran<F: Future>(&self, work: F) -> F::Output {
        self.within(work, Duration::from_hours(24))
            .expect("the work ends within a day")
    }

    fn seconds(&self) -> i64 {
        self.clock.now().as_second()
    }
}

fn hello(event: Result<Event, Error>) -> Option<u64> {
    match event {
        Ok(Event::Hello { connections }) => connections,
        other => panic!("no hello: {other:?}"),
    }
}

fn envelope(event: Result<Event, Error>) -> Envelope {
    match event {
        Ok(Event::Envelope(envelope)) => envelope,
        other => panic!("no envelope: {other:?}"),
    }
}

#[test]
fn a_session_asks_for_an_address_connects_there_and_hands_over_what_slack_delivers() {
    let held = Held::new();
    let http = opening(ScriptedHttp::default(), ADDRESS);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(text(ENVELOPE))
        .expects(r#"{"envelope_id":"e-1"}"#);
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let mut driven = held.driven(&sockets, &http);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    let delivered = envelope(held.ran(driven.next()));
    assert_eq!(delivered.id(), "e-1");
    assert_eq!(held.ran(driven.acknowledge("e-1", None)), Ok(()));
    assert_eq!(
        sockets.transcript(),
        [OPENED, r#"T: {"envelope_id":"e-1"}"#]
    );
    let sent = http.sent();
    assert_eq!(sent[0].url.redacted(), OPEN);
    assert_eq!(sockets.opened()[0].most, 4 * 1024 * 1024);
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn an_address_that_could_not_be_had_is_asked_for_again_after_the_wait() {
    let held = Held::new();
    let http = ScriptedHttp::default().unreached(Method::Post, OPEN);
    let http = opening(http, ADDRESS);
    let socket = ScriptedWebSocket::default().receives(text(HELLO)).silent();
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let mut driven = held.driven(&sockets, &http);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(held.seconds(), 1);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_refused_token_stops_the_session_for_good() {
    let held = Held::new();
    let refused = Response::new(
        200,
        Headers::new(),
        r#"{"ok": false, "error": "invalid_auth"}"#,
    );
    let http = ScriptedHttp::default().answering(Method::Post, OPEN, refused);
    let sockets = ScriptedWebSockets::default();
    let mut driven = held.driven(&sockets, &http);
    let stopped = held.ran(driven.next()).unwrap_err();
    assert_eq!(stopped.reason(), Reason::Refused);
    assert_eq!(held.ran(driven.next()), Err(stopped));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_connection_about_to_end_is_taken_over_by_the_next_once_slack_greets_it() {
    let held = Held::new();
    let http = opening(opening(ScriptedHttp::default(), ADDRESS), NEXT);
    let old = ScriptedWebSocket::default()
        .receives(text(LASTING))
        .silent();
    let new = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(text(ENVELOPE))
        .expects(r#"{"envelope_id":"e-1"}"#);
    let sockets = ScriptedWebSockets::default()
        .opening(ADDRESS, old)
        .opening(NEXT, new);
    let mut driven = held
        .driven(&sockets, &http)
        .silence(Duration::from_hours(2));
    assert_eq!(hello(held.ran(driven.next())), Some(2));
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    // Renewed five minutes before the hour Slack said the first lasts.
    assert_eq!(held.seconds(), 3300);
    assert_eq!(envelope(held.ran(driven.next())).id(), "e-1");
    assert_eq!(held.ran(driven.acknowledge("e-1", None)), Ok(()));
    assert_eq!(
        sockets.transcript(),
        [OPENED, OPENED, "CLOSE 1000", r#"T: {"envelope_id":"e-1"}"#]
    );
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_disconnect_closes_the_connection_and_asks_for_another() {
    let held = Held::new();
    let http = opening(opening(ScriptedHttp::default(), ADDRESS), NEXT);
    let old = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(text(
            r#"{"type":"disconnect","reason":"refresh_requested"}"#,
        ));
    let new = ScriptedWebSocket::default().receives(text(HELLO));
    let sockets = ScriptedWebSockets::default()
        .opening(ADDRESS, old)
        .opening(NEXT, new);
    let mut driven = held.driven(&sockets, &http);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(sockets.transcript(), [OPENED, "CLOSE 1000", OPENED]);
    assert_eq!(held.seconds(), 1);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_silent_connection_is_pinged_and_then_given_up() {
    let held = Held::new();
    let http = opening(opening(ScriptedHttp::default(), ADDRESS), NEXT);
    let old = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .pings(true)
        .silent();
    let new = ScriptedWebSocket::default().receives(text(HELLO));
    let sockets = ScriptedWebSockets::default()
        .opening(ADDRESS, old)
        .opening(NEXT, new);
    let mut driven = held.driven(&sockets, &http).silence(SECOND * 5);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(sockets.transcript(), [OPENED, "PING", "CLOSE 1000", OPENED]);
    assert_eq!(held.seconds(), 11);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_socket_that_cannot_be_opened_or_breaks_off_is_a_lost_connection() {
    let held = Held::new();
    let http = opening(opening(ScriptedHttp::default(), ADDRESS), NEXT);
    let new = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .breaks(UnansweredKind::Broken);
    let sockets = ScriptedWebSockets::default()
        .unreached(ADDRESS)
        .opening(NEXT, new)
        .silent(ADDRESS);
    let http = opening(http, ADDRESS);
    let mut driven = held.driven(&sockets, &http);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(held.seconds(), 1);
    assert_eq!(held.within(driven.next(), SECOND * 5), None);
    assert_eq!(sockets.transcript(), [OPENED, OPENED, OPENED]);
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_frame_that_is_not_read_is_handed_over_and_the_session_goes_on() {
    let held = Held::new();
    let http = opening(ScriptedHttp::default(), ADDRESS);
    let socket = ScriptedWebSocket::default()
        .receives(Received::Binary(vec![1]))
        .receives(text("[]"))
        .receives(Received::Heard)
        .receives(text(HELLO));
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let mut driven = held.driven(&sockets, &http);
    for reason in [Reason::Unreadable, Reason::Malformed] {
        match held.ran(driven.next()) {
            Ok(Event::Unreadable(error)) => assert_eq!(error.reason(), reason),
            other => panic!("not unreadable: {other:?}"),
        }
    }
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn an_acknowledgement_needs_a_connection_and_one_that_fails_loses_it() {
    let held = Held::new();
    let http = opening(opening(ScriptedHttp::default(), ADDRESS), NEXT);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .breaks(UnansweredKind::Broken);
    let sockets = ScriptedWebSockets::default()
        .opening(ADDRESS, socket)
        .silent(NEXT);
    let mut driven = held.driven(&sockets, &http);
    let early = held.ran(driven.acknowledge("e-1", None));
    assert_eq!(early.unwrap_err().reason(), Reason::NotReady);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    let payload = held.ran(driven.acknowledge("e-1", Some("not json")));
    assert_eq!(payload.unwrap_err().reason(), Reason::Payload);
    let broken = held.ran(driven.acknowledge("e-1", None));
    assert_eq!(broken.unwrap_err().reason(), Reason::NotReady);
    assert_eq!(held.within(driven.next(), SECOND * 2), None);
    assert_eq!(
        sockets.transcript(),
        [OPENED, r#"T: {"envelope_id":"e-1"}"#, "CLOSE 1000", OPENED]
    );
}

#[test]
fn a_stopped_session_closes_every_connection() {
    let held = Held::new();
    let http = opening(ScriptedHttp::default(), ADDRESS);
    let socket = ScriptedWebSocket::default().receives(text(HELLO)).silent();
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let mut driven = held.driven(&sockets, &http);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    held.ran(driven.stop());
    assert_eq!(sockets.transcript(), [OPENED, "CLOSE 1000"]);
}

#[test]
fn a_session_that_waits_for_nothing_says_so() {
    let held = Held::new();
    let http = ScriptedHttp::default();
    let sockets = ScriptedWebSockets::default();
    let mut session = Session::new(
        Secret::new("t".to_owned()),
        Settings::new(),
        FakeRandom::of([]),
    );
    session.stop();
    let mut driven = Driven::new(session, &sockets, &http, &held.clock, &held.timer);
    assert_eq!(
        held.ran(driven.next()).unwrap_err().reason(),
        Reason::NotReady
    );
}

#[test]
fn a_driven_session_shows_no_token_and_can_be_handed_to_another_thread() {
    fn sendable(_: impl Future + Send) {}
    let held = Held::new();
    let http = ScriptedHttp::default();
    let sockets = ScriptedWebSockets::default();
    let mut driven = held.driven(&sockets, &http);
    let shown = format!("{driven:?}");
    assert!(!shown.contains("app-level-token"), "{shown}");
    assert!(shown.contains("links: []"), "{shown}");
    sendable(driven.next());
    sendable(driven.acknowledge("e-1", None));
}

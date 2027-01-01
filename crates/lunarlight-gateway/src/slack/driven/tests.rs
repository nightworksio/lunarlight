use lunarlight_http::{Headers, HttpError, Method, Response, UnansweredKind};
use lunarlight_secret::Secret;
use lunarlight_socket::{Received, SocketError};
use lunarlight_testkit::{
    FakeRandom, ScriptedHttp, ScriptedWebSocket, ScriptedWebSockets, StoppedClock, StoppedTimer,
    sendable,
};

use super::*;
use crate::driven::testing::Held;
use crate::error::Reason;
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

type Under<'a> = Driven<
    FakeRandom,
    &'a ScriptedWebSockets,
    &'a ScriptedHttp,
    &'a StoppedClock,
    &'a StoppedTimer,
>;

/// The session, asking through `http` and carried over `sockets` on
/// `held`'s time.
fn carried<'a>(
    held: &'a Held,
    sockets: &'a ScriptedWebSockets,
    http: &'a ScriptedHttp,
) -> Under<'a> {
    let session = Session::new(
        Secret::new("app-level-token".to_owned()),
        Settings::new(),
        FakeRandom::of([]),
    )
    .unwrap();
    Driven::new(session, sockets, http, &held.clock, &held.timer)
}

fn hello(event: Result<Event, Error>) -> Option<u64> {
    match event {
        Ok(Event::Hello { connections }) => connections,
        other => panic!("no hello: {other:?}"),
    }
}

/// Which connection was lost, why, and the wait, where `event` says one
/// was.
fn lost(event: Result<Event, Error>) -> (Option<u64>, Lost, Duration) {
    match event {
        Ok(Event::Lost { link, cause, wait }) => (link.map(Link::get), cause, wait),
        other => panic!("no lost connection: {other:?}"),
    }
}

/// The kind of what went unanswered, where `cause` holds it.
fn unanswered(cause: &Lost) -> Option<UnansweredKind> {
    let request = cause.unanswered().map(HttpError::unanswered);
    request.or_else(|| cause.connection().map(SocketError::unanswered))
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
    let mut driven = carried(&held, &sockets, &http);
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
    // The session the driver carries is the one it was given.
    assert_eq!(driven.session().opening().url.redacted(), OPEN);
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
    let mut driven = carried(&held, &sockets, &http);
    let (link, cause, wait) = lost(held.ran(driven.next()));
    assert_eq!((link, cause.kind(), wait), (None, "unanswered", SECOND));
    assert!(unanswered(&cause).is_some());
    assert_eq!(held.seconds(), 0);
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
    let mut driven = carried(&held, &sockets, &http);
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
    let mut driven = carried(&held, &sockets, &http).silence(Duration::from_hours(2));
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
fn a_connection_slack_is_about_to_end_is_closed_once_another_is_greeted() {
    let held = Held::new();
    let http = opening(opening(ScriptedHttp::default(), ADDRESS), NEXT);
    let old = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(text(
            r#"{"type":"disconnect","reason":"refresh_requested"}"#,
        ))
        .silent();
    let new = ScriptedWebSocket::default().receives(text(HELLO));
    let sockets = ScriptedWebSockets::default()
        .opening(ADDRESS, old)
        .opening(NEXT, new);
    let mut driven = carried(&held, &sockets, &http);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(
        lost(held.ran(driven.next())),
        (Some(1), Lost::Asked, SECOND)
    );
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(sockets.transcript(), [OPENED, OPENED, "CLOSE 1000"]);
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
    let mut driven = carried(&held, &sockets, &http).silence(SECOND * 5);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(
        lost(held.ran(driven.next())),
        (Some(1), Lost::Silent, SECOND)
    );
    assert_eq!(held.seconds(), 10);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(sockets.transcript(), [OPENED, "PING", "CLOSE 1000", OPENED]);
    assert_eq!(held.seconds(), 11);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_silence_of_zero_pings_no_connection_and_keeps_each() {
    let held = Held::new();
    let http = opening(ScriptedHttp::default(), ADDRESS);
    let socket = ScriptedWebSocket::default().receives(text(HELLO)).silent();
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let mut driven = carried(&held, &sockets, &http).silence(Duration::ZERO);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    // Nothing is done until the session renews it, five minutes before the
    // hour is over.
    assert_eq!(held.within(driven.next(), Duration::from_mins(54)), None);
    assert_eq!(sockets.transcript(), [OPENED]);
    assert_eq!(http.finish(), Ok(()));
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
    let mut driven = carried(&held, &sockets, &http);
    let (link, cause, wait) = lost(held.ran(driven.next()));
    assert_eq!((link, cause.kind(), wait), (Some(1), "unopened", SECOND));
    assert_eq!(unanswered(&cause), Some(UnansweredKind::Unconnected));
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    assert_eq!(held.seconds(), 1);
    let (link, cause, wait) = lost(held.ran(driven.next()));
    assert_eq!((link, cause.kind(), wait), (Some(2), "broke_off", SECOND));
    assert_eq!(unanswered(&cause), Some(UnansweredKind::Broken));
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
    let mut driven = carried(&held, &sockets, &http);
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
    let mut driven = carried(&held, &sockets, &http);
    let early = held.ran(driven.acknowledge("e-1", None));
    assert_eq!(early.unwrap_err().reason(), Reason::NotReady);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    let payload = held.ran(driven.acknowledge("e-1", Some("not json")));
    assert_eq!(payload.unwrap_err().reason(), Reason::Payload);
    let broken = held.ran(driven.acknowledge("e-1", None));
    assert_eq!(broken.unwrap_err().reason(), Reason::NotReady);
    let (link, cause, wait) = lost(held.ran(driven.next()));
    assert_eq!((link, cause.kind(), wait), (Some(1), "broke_off", SECOND));
    assert_eq!(held.within(driven.next(), SECOND * 2), None);
    assert_eq!(
        sockets.transcript(),
        [OPENED, r#"T: {"envelope_id":"e-1"}"#, "CLOSE 1000", OPENED]
    );
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_stopped_session_closes_every_connection() {
    let held = Held::new();
    let http = opening(ScriptedHttp::default(), ADDRESS);
    let socket = ScriptedWebSocket::default().receives(text(HELLO)).silent();
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let mut driven = carried(&held, &sockets, &http);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    held.ran(driven.stop());
    assert_eq!(sockets.transcript(), [OPENED, "CLOSE 1000"]);
    assert_eq!(http.finish(), Ok(()));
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
    )
    .unwrap();
    session.stop();
    let mut driven = Driven::new(session, &sockets, &http, &held.clock, &held.timer);
    assert_eq!(
        held.ran(driven.next()).unwrap_err().reason(),
        Reason::NotReady
    );
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_driven_session_shows_no_token_and_can_be_handed_to_another_thread() {
    let held = Held::new();
    let http = ScriptedHttp::default();
    let sockets = ScriptedWebSockets::default();
    let mut driven = carried(&held, &sockets, &http);
    let shown = format!("{driven:?}");
    assert!(!shown.contains("app-level-token"), "{shown}");
    assert!(shown.contains("connections: 0"), "{shown}");
    drop(sendable(driven.next()));
    drop(sendable(driven.acknowledge("e-1", None)));
    assert_eq!(http.finish(), Ok(()));
}

// The loop reads the session through these alone, and one that answered
// otherwise would spin the loop rather than fail a test of it.
#[test]
fn the_driver_is_told_the_session_s_own_deadline_and_tick() {
    let mut session = Session::new(
        Secret::new("app-level-token".to_owned()),
        Settings::new(),
        FakeRandom::of([]),
    )
    .unwrap();
    assert_eq!(Carried::deadline(&session), None);
    let now = Timestamp::UNIX_EPOCH;
    assert_eq!(Carried::start(&mut session, now).len(), 1);
    session.answered(now, &Ok(Response::new(500, Headers::new(), "")));
    let due = Carried::deadline(&session).unwrap();
    assert!(due > now, "{due}");
    assert_eq!(Carried::tick(&mut session, due).len(), 1);
}

#[test]
fn a_frame_heard_puts_off_the_ping_of_a_silent_connection() {
    let held = Held::new();
    let http = opening(ScriptedHttp::default(), ADDRESS);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives_at(Received::Heard, SECOND * 4, &held.timer)
        .pings(true)
        .silent();
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let mut driven = carried(&held, &sockets, &http).silence(SECOND * 5);
    assert_eq!(hello(held.ran(driven.next())), Some(1));
    // Silent for five seconds from the fourth, it is pinged at the ninth.
    assert_eq!(held.within(driven.next(), SECOND * 8), None);
    assert_eq!(sockets.transcript(), [OPENED]);
    assert_eq!(held.within(driven.next(), SECOND * 2), None);
    assert_eq!(sockets.transcript(), [OPENED, "PING"]);
    assert_eq!(http.finish(), Ok(()));
}

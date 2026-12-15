use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::Secret;
use lunarlight_socket::Received;
use lunarlight_testkit::{
    FakeClock, FakeRandom, FakeTimer, ScriptedWebSocket, ScriptedWebSockets, sendable,
};

use super::*;
use crate::discord::{ENDING_CLOSE, GATEWAY, Identify, Settings};
use crate::driven::testing::Held;
use crate::error::Reason;

const SECOND: Duration = Duration::from_secs(1);
const HELLO: &str = r#"{"op":10,"d":{"heartbeat_interval":40000}}"#;
const IDENTIFY: &str = r#"{"op":2,"d":{"token":"bot-token","intents":512,"properties":{"os":"linux","browser":"my-bot","device":"my-bot"}}}"#;
const READY: &str = r#"{"op":0,"s":1,"t":"READY","d":{"session_id":"abc","resume_gateway_url":"wss://resume.discord.gg"}}"#;
const RESUME: &str = r#"{"op":6,"d":{"token":"bot-token","session_id":"abc","seq":1}}"#;
const RESUMED: &str = "wss://resume.discord.gg/?v=10&encoding=json";
const BEAT: &str = r#"{"op":1,"d":1}"#;
const ACK: &str = r#"{"op":11}"#;

fn text(frame: &str) -> Received {
    Received::Text(frame.to_owned())
}

fn session() -> Session<FakeRandom> {
    let identify = Identify::new(1 << 9).properties("linux", "my-bot", "my-bot");
    Session::new(
        Secret::new("bot-token".to_owned()),
        identify,
        Settings::new(),
        FakeRandom::of([]),
    )
}

/// A socket Discord greets and takes the session up on.
fn greeted() -> ScriptedWebSocket {
    ScriptedWebSocket::default()
        .receives(text(HELLO))
        .expects(IDENTIFY)
        .receives(text(READY))
}

/// The session, carried over `sockets` on `held`'s time.
fn carried<'a>(
    held: &'a Held,
    sockets: &'a ScriptedWebSockets,
) -> Driven<FakeRandom, &'a ScriptedWebSockets, &'a FakeClock, &'a FakeTimer> {
    Driven::new(session(), sockets, &held.clock, &held.timer)
}

/// Why the connection was lost, and the wait, where `event` says it was.
fn lost(event: Result<Event, Error>) -> (Lost, Duration) {
    match event {
        Ok(Event::Lost { cause, wait }) => (cause, wait),
        other => panic!("no lost connection: {other:?}"),
    }
}

fn named(event: Result<Event, Error>) -> String {
    match event {
        Ok(Event::Dispatch(dispatch)) => dispatch.name().to_owned(),
        other => panic!("no dispatch: {other:?}"),
    }
}

#[test]
fn a_session_is_carried_over_a_socket_identified_and_dispatched_to() {
    let held = Held::new();
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, greeted());
    let mut driven = carried(&held, &sockets);
    assert_eq!(named(held.ran(driven.next())), "READY");
    assert_eq!(held.seconds(), 0);
    assert_eq!(
        sockets.transcript(),
        [
            "open wss://gateway.discord.gg/?[REDACTED]",
            r#"T: {"op":2,"d":{"token":[REDACTED],"intents":512,"properties":{"os":"linux","browser":"my-bot","device":"my-bot"}}}"#,
        ]
    );
    let opened = sockets.opened();
    assert_eq!(opened[0].most, 4 * 1024 * 1024);
    assert_eq!(
        driven.session().session_id().map(|id| id.expose().as_str()),
        Some("abc")
    );
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_beat_goes_out_when_its_deadline_comes_on_the_callers_clock() {
    let held = Held::new();
    let socket = greeted()
        .expects(BEAT)
        .receives_at(text(ACK), SECOND * 40, &held.timer)
        .receives_at(
            text(r#"{"op":0,"s":2,"t":"MESSAGE_CREATE","d":{}}"#),
            SECOND * 45,
            &held.timer,
        );
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let mut driven = carried(&held, &sockets).silence(SECOND * 60);
    assert_eq!(named(held.ran(driven.next())), "READY");
    assert_eq!(named(held.ran(driven.next())), "MESSAGE_CREATE");
    assert_eq!(held.seconds(), 45);
    assert_eq!(sockets.transcript()[2], format!("T: {BEAT}"));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_socket_that_cannot_be_opened_is_a_lost_connection_opened_again_after_the_wait() {
    let held = Held::new();
    let sockets = ScriptedWebSockets::default()
        .unreached(GATEWAY)
        .opening(GATEWAY, greeted());
    let mut driven = carried(&held, &sockets);
    let (cause, wait) = lost(held.ran(driven.next()));
    assert_eq!(
        cause.unanswered().map(HttpError::unanswered),
        Some(UnansweredKind::Unconnected)
    );
    assert_eq!(
        (cause.kind(), wait, held.seconds()),
        ("unopened", SECOND, 0)
    );
    assert!(
        cause
            .to_string()
            .starts_with("the connection could not be opened: ")
    );
    assert_eq!(named(held.ran(driven.next())), "READY");
    assert_eq!(held.seconds(), 1);
    assert_eq!(sockets.opened().len(), 2);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_frame_that_is_not_read_is_handed_over_and_the_session_goes_on() {
    let held = Held::new();
    let socket = ScriptedWebSocket::default()
        .receives(Received::Binary(vec![1, 2]))
        .receives(text("not json"))
        .receives(Received::Heard)
        .receives(text(HELLO))
        .expects(IDENTIFY)
        .receives(text(READY));
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let mut driven = carried(&held, &sockets);
    for _ in 0..2 {
        match held.ran(driven.next()) {
            Ok(Event::Unreadable(error)) => assert_eq!(error.reason(), Reason::Unreadable),
            other => panic!("not unreadable: {other:?}"),
        }
    }
    assert_eq!(named(held.ran(driven.next())), "READY");
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_close_reconnecting_cannot_help_stops_the_session_for_good() {
    let held = Held::new();
    let socket = greeted().receives(Received::Closed(Some(4004)));
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let mut driven = carried(&held, &sockets);
    assert_eq!(named(held.ran(driven.next())), "READY");
    let stopped = held.ran(driven.next()).unwrap_err();
    assert_eq!(stopped.reason(), Reason::Closed);
    assert_eq!(stopped.code(), Some(4004));
    assert_eq!(held.ran(driven.next()), Err(stopped));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_close_that_keeps_the_session_resumes_it_where_discord_said() {
    let held = Held::new();
    let first_socket = greeted().receives(Received::Closed(Some(4000)));
    let second = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .expects(RESUME)
        .receives(text(r#"{"op":0,"s":2,"t":"RESUMED","d":null}"#));
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, first_socket)
        .opening(RESUMED, second);
    let mut driven = carried(&held, &sockets);
    assert_eq!(named(held.ran(driven.next())), "READY");
    assert_eq!(
        lost(held.ran(driven.next())),
        (Lost::Closed(Some(4000)), SECOND)
    );
    assert_eq!(named(held.ran(driven.next())), "RESUMED");
    assert_eq!(held.seconds(), 1);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_silent_socket_is_pinged_then_given_up_and_closed_so_the_session_is_kept() {
    let held = Held::new();
    let socket = greeted().pings(true).silent();
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, socket)
        .silent(RESUMED);
    let mut driven = carried(&held, &sockets).silence(SECOND * 5);
    assert_eq!(named(held.ran(driven.next())), "READY");
    assert_eq!(lost(held.ran(driven.next())), (Lost::Silent, SECOND));
    assert_eq!(held.seconds(), 10);
    assert_eq!(held.within(driven.next(), SECOND), None);
    assert_eq!(
        sockets.transcript()[2..],
        [
            "PING",
            "CLOSE 4200",
            "open wss://resume.discord.gg/?[REDACTED]"
        ]
    );
    assert_eq!(held.seconds(), 11);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_socket_that_cannot_ping_is_left_to_the_sessions_own_deadlines() {
    let held = Held::new();
    let socket = greeted()
        .pings(false)
        .expects(BEAT)
        .receives_at(text(ACK), SECOND * 40, &held.timer)
        .silent();
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let mut driven = carried(&held, &sockets).silence(SECOND * 5);
    assert_eq!(named(held.ran(driven.next())), "READY");
    assert_eq!(held.within(driven.next(), SECOND * 41), None);
    assert_eq!(
        sockets.transcript()[2..],
        ["PING".to_owned(), format!("T: {BEAT}")]
    );
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_socket_that_breaks_off_or_fails_a_send_is_a_lost_connection() {
    let held = Held::new();
    let socket = greeted().breaks(UnansweredKind::Broken);
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, socket)
        .silent(RESUMED);
    let mut driven = carried(&held, &sockets);
    assert_eq!(named(held.ran(driven.next())), "READY");
    let (cause, wait) = lost(held.ran(driven.next()));
    assert_eq!((cause.kind(), wait), ("broke_off", SECOND));
    assert_eq!(
        cause.unanswered().map(HttpError::unanswered),
        Some(UnansweredKind::Broken)
    );
    assert_eq!(held.within(driven.next(), SECOND * 2), None);
    assert_eq!(
        sockets.transcript()[2..],
        ["open wss://resume.discord.gg/?[REDACTED]"]
    );

    let held = Held::new();
    let socket = greeted().breaks(UnansweredKind::Broken);
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, socket)
        .silent(RESUMED);
    let mut driven = carried(&held, &sockets);
    assert_eq!(named(held.ran(driven.next())), "READY");
    let refused = held.ran(driven.send(3, r#"{"status":"idle"}"#));
    assert_eq!(refused.unwrap_err().reason(), Reason::NotReady);
    assert_eq!(lost(held.ran(driven.next())).0.kind(), "broke_off");
    assert_eq!(held.within(driven.next(), SECOND * 2), None);
    assert_eq!(
        sockets.transcript()[2..],
        [
            r#"T: {"op":3,"d":{"status":"idle"}}"#,
            "CLOSE 4200",
            "open wss://resume.discord.gg/?[REDACTED]"
        ]
    );

    // A frame the session sends of its own that cannot go loses the
    // connection as well, and the session connects again.
    let held = Held::new();
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .breaks(UnansweredKind::Broken);
    let sockets = ScriptedWebSockets::default()
        .opening(GATEWAY, socket)
        .silent(GATEWAY);
    let mut driven = carried(&held, &sockets);
    assert_eq!(lost(held.ran(driven.next())).0.kind(), "broke_off");
    assert_eq!(held.within(driven.next(), SECOND * 10), None);
    let identified = sockets.transcript();
    assert!(identified[1].starts_with(r#"T: {"op":2,"#));
    assert_eq!(
        identified[2..],
        ["CLOSE 4200", "open wss://gateway.discord.gg/?[REDACTED]"]
    );
}

#[test]
fn what_the_caller_sends_goes_out_once_discord_took_the_session_up() {
    let held = Held::new();
    let socket = greeted().expects(r#"{"op":3,"d":{"status":"idle"}}"#);
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, socket);
    let mut driven = carried(&held, &sockets);
    let early = held.ran(driven.send(3, r#"{"status":"idle"}"#));
    assert_eq!(early.unwrap_err().reason(), Reason::NotReady);
    assert_eq!(named(held.ran(driven.next())), "READY");
    assert_eq!(held.ran(driven.send(3, r#"{"status":"idle"}"#)), Ok(()));
    let reserved = held.ran(driven.send(1, "null"));
    assert_eq!(reserved.unwrap_err().reason(), Reason::Reserved);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_suspended_session_closes_so_discord_keeps_it_and_says_how_to_take_it_up() {
    let held = Held::new();
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, greeted());
    let mut driven = carried(&held, &sockets);
    assert_eq!(named(held.ran(driven.next())), "READY");
    let resumable = held.ran(driven.suspend()).unwrap();
    assert_eq!(resumable.sequence(), 1);
    assert_eq!(resumable.url(), Some("wss://resume.discord.gg/"));
    assert_eq!(sockets.transcript().last().unwrap(), "CLOSE 4200");
}

#[test]
fn a_stopped_session_closes_so_discord_ends_it() {
    let held = Held::new();
    let sockets = ScriptedWebSockets::default().opening(GATEWAY, greeted());
    let mut driven = carried(&held, &sockets);
    assert_eq!(named(held.ran(driven.next())), "READY");
    held.ran(driven.stop());
    assert_eq!(
        sockets.transcript().last().unwrap(),
        &format!("CLOSE {ENDING_CLOSE}")
    );
    let held = Held::new();
    let sockets = ScriptedWebSockets::default();
    held.ran(carried(&held, &sockets).stop());
    assert_eq!(sockets.transcript(), Vec::<String>::new());
}

#[test]
fn a_session_that_waits_for_nothing_says_so() {
    let held = Held::new();
    let sockets = ScriptedWebSockets::default();
    let mut session = session();
    session.stop();
    let mut driven = Driven::new(session, &sockets, &held.clock, &held.timer);
    let error = held.ran(driven.next()).unwrap_err();
    assert_eq!(error.reason(), Reason::NotReady);
}

#[test]
fn a_driven_session_shows_no_token_and_can_be_handed_to_another_thread() {
    let held = Held::new();
    let sockets = ScriptedWebSockets::default();
    let mut driven = carried(&held, &sockets);
    let shown = format!("{driven:?}");
    assert!(!shown.contains("bot-token"), "{shown}");
    assert!(shown.contains("connections: 0"), "{shown}");
    drop(sendable(driven.next()));
    drop(sendable(driven.send(3, "{}")));
    assert_eq!(held.clock.now(), Timestamp::UNIX_EPOCH, "nothing ran");
}

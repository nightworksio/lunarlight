use std::future::{Future, pending, ready};

use lunarlight_gateway::discord::{Dispatch, GATEWAY, Identify, RESUMING_CLOSE, Session, Settings};
use lunarlight_gateway::slack::{Acknowledged, Envelope};
use lunarlight_gateway::{Flow, Reason};
use lunarlight_http::{Headers, Method, Response};
use lunarlight_secret::Secret;
use lunarlight_socket::Received;
use lunarlight_testkit::{
    FakeRandom, ScriptedHttp, ScriptedWebSocket, ScriptedWebSockets, StoppedClock, StoppedTimer,
};

use super::*;
use lunarlight_testkit::gateway::slack::{ADDRESS, OPEN, opening};

const HELLO: &str = r#"{"op":10,"d":{"heartbeat_interval":40000}}"#;
const IDENTIFY: &str = r#"{"op":2,"d":{"token":"bot-token","intents":512,"properties":{"os":"linux","browser":"my-bot","device":"my-bot"}}}"#;
const READY: &str = r#"{"op":0,"s":1,"t":"READY","d":{"session_id":"abc","resume_gateway_url":"wss://resume.discord.gg"}}"#;

fn text(frame: &str) -> Received {
    Received::Text(frame.to_owned())
}

fn discord_over<'a>(
    sockets: &'a ScriptedWebSockets,
    clock: &'a StoppedClock,
    timer: &'a StoppedTimer,
) -> discord::Driven<FakeRandom, &'a ScriptedWebSockets, &'a StoppedClock, &'a StoppedTimer> {
    let identify = Identify::new(1 << 9).properties("linux", "my-bot", "my-bot");
    let token = Secret::new("bot-token".to_owned());
    let session = Session::new(token, identify, Settings::new(), FakeRandom::of([]));
    discord::Driven::new(session, sockets, clock, timer)
}

/// A bot that stops on the first dispatch where `stops` says so.
struct Bot {
    stops: bool,
}

impl discord::Handler for Bot {
    fn dispatched(&self, _: Dispatch) -> impl Future<Output = Flow> + Send {
        ready(if self.stops { Flow::Stop } else { Flow::On })
    }
}

#[test]
fn a_discord_session_the_bot_stops_is_kept_on_discords_side() {
    let (clock, sockets) = (StoppedClock::default(), ScriptedWebSockets::default());
    let timer = StoppedTimer::new(&clock);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .expects(IDENTIFY)
        .receives(text(READY));
    let sockets = sockets.opening(GATEWAY, socket);
    let driven = discord_over(&sockets, &clock, &timer);
    let served = serve_discord(driven, &Bot { stops: true }, pending());
    let kept = timer.ran(served).unwrap().unwrap().unwrap();
    assert_eq!(kept.sequence(), 1);
    let closed = format!("CLOSE {RESUMING_CLOSE}");
    assert_eq!(sockets.transcript().last(), Some(&closed));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_discord_session_the_process_stops_while_it_waits_loses_nothing() {
    let (clock, sockets) = (StoppedClock::default(), ScriptedWebSockets::default());
    let timer = StoppedTimer::new(&clock);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .expects(IDENTIFY)
        .silent();
    let sockets = sockets.opening(GATEWAY, socket);
    let driven = discord_over(&sockets, &clock, &timer);
    let served = serve_discord(driven, &Bot { stops: false }, ready(()));
    // Discord took nothing up, so there is nothing to keep.
    assert_eq!(timer.ran(served).unwrap(), Ok(None));
    let closed = format!("CLOSE {RESUMING_CLOSE}");
    assert_eq!(sockets.transcript().last(), Some(&closed));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_discord_session_that_stops_is_told_and_nothing_is_kept() {
    let (clock, sockets) = (StoppedClock::default(), ScriptedWebSockets::default());
    let timer = StoppedTimer::new(&clock);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .expects(IDENTIFY)
        .receives(Received::Closed(Some(4004)));
    let sockets = sockets.opening(GATEWAY, socket);
    let driven = discord_over(&sockets, &clock, &timer);
    let served = serve_discord(driven, &Bot { stops: false }, pending());
    let stopped = timer.ran(served).unwrap().unwrap_err();
    assert_eq!(
        (stopped.reason(), stopped.code()),
        (Reason::Closed, Some(4004))
    );
    assert_eq!(sockets.finish(), Ok(()));
}

const HELLO_SLACK: &str = r#"{"type":"hello","num_connections":1}"#;
const ENVELOPE: &str = r#"{"envelope_id":"e-1","type":"events_api","payload":{"event":{}}}"#;

/// An app that acknowledges each envelope, and stops after it where `stops`
/// says so.
struct App {
    stops: bool,
}

impl slack::Handler for App {
    fn envelope(&self, _: Envelope) -> impl Future<Output = Acknowledged> + Send {
        let flow = if self.stops { Flow::Stop } else { Flow::On };
        ready(Acknowledged::new().then(flow))
    }
}

fn slack_over<'a>(
    sockets: &'a ScriptedWebSockets,
    http: &'a ScriptedHttp,
    clock: &'a StoppedClock,
    timer: &'a StoppedTimer,
) -> slack::Driven<
    FakeRandom,
    &'a ScriptedWebSockets,
    &'a ScriptedHttp,
    &'a StoppedClock,
    &'a StoppedTimer,
> {
    let token = Secret::new("app-level-token".to_owned());
    let session = slack::Session::new(token, slack::Settings::new(), FakeRandom::of([]));
    slack::Driven::new(session.unwrap(), sockets, http, clock, timer)
}

#[test]
fn a_slack_session_is_ended_once_the_app_or_the_process_stops_it() {
    let (clock, http) = (StoppedClock::default(), opening());
    let timer = StoppedTimer::new(&clock);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO_SLACK))
        .receives(text(ENVELOPE))
        .expects(r#"{"envelope_id":"e-1"}"#);
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let driven = slack_over(&sockets, &http, &clock, &timer);
    let served = serve_slack(driven, &App { stops: true }, pending());
    assert_eq!(timer.ran(served).unwrap(), Ok(()));
    assert_eq!(
        sockets.transcript().last().map(String::as_str),
        Some("CLOSE 1000")
    );
    assert_eq!(sockets.finish(), Ok(()));
    assert_eq!(http.finish(), Ok(()));
    // Stopped by the process while it waits, it is ended all the same.
    let http = opening();
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO_SLACK))
        .silent();
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let driven = slack_over(&sockets, &http, &clock, &timer);
    let served = serve_slack(driven, &App { stops: false }, ready(()));
    assert_eq!(timer.ran(served).unwrap(), Ok(()));
    assert_eq!(sockets.finish(), Ok(()));
    assert_eq!(http.finish(), Ok(()));
}

#[test]
fn a_slack_session_slack_will_not_have_is_told() {
    let (clock, sockets) = (StoppedClock::default(), ScriptedWebSockets::default());
    let timer = StoppedTimer::new(&clock);
    let body = r#"{"ok": false, "error": "invalid_auth"}"#;
    let refused = Response::new(200, Headers::new(), body);
    let http = ScriptedHttp::default().answering(Method::Post, OPEN, refused);
    let driven = slack_over(&sockets, &http, &clock, &timer);
    let served = serve_slack(driven, &App { stops: false }, pending());
    assert_eq!(
        timer.ran(served).unwrap().unwrap_err().reason(),
        Reason::Refused
    );
    assert_eq!(http.finish(), Ok(()));
    assert_eq!(sockets.finish(), Ok(()));
}

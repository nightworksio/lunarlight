//! `lunarlight_gateway::slack::Session` reads any answer to its request for
//! a connection, any frame, any close and any time handed to it in any
//! order without stopping the process, and holds to what it promises
//! whatever it was handed: it connects only under its domains, with the
//! ticket kept secret; every frame it sends is one JSON object that names
//! the envelope it acknowledges, over a connection it opened; it closes
//! only connections it opened, with its one code; it holds no more than
//! two at once; a frame it refuses leaves it as it was; and once stopped it
//! does nothing more.
//!
//! The same session carried by `slack::Driven`, over sockets that receive
//! the same frames and closes and an `Http` that always answers with an
//! address, ends within its time, sends only acknowledgements, and closes
//! only with its code.
//!
//! The answers, the frames, the times, the draws and the acknowledgements
//! are all the fuzzer's. The limits are small, so every bound is reached.

#![no_main]

use std::collections::VecDeque;
use std::future::{pending, ready};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_clock::Timer as _;
use lunarlight_gateway::Limits;
use lunarlight_gateway::slack::{CLOSE, Driven, Effect, Event, Link, Session, Settings};
use lunarlight_http::{Headers, Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_port::first;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_slack::API;
use lunarlight_socket::{DynWebSocket, Handshake, Received, SocketError, WebSocket, WebSockets};
use lunarlight_testkit::{FakeRandom, StoppedClock, StoppedTimer};
use serde::de::IgnoredAny;

/// The texts the sockets of a driven session receive, in turn across them,
/// a close where there is none.
#[derive(Clone, Default)]
struct Frames(Arc<Mutex<VecDeque<Option<String>>>>);

impl WebSockets for Frames {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, SocketError> {
        assert!(handshake.url.to_string().ends_with("?[REDACTED]"));
        Ok(Box::new(self.clone()))
    }
}

impl WebSocket for Frames {
    async fn send(&mut self, frame: SecretText) -> Result<(), SocketError> {
        let value: serde_json::Value = serde_json::from_str(&frame.expose()).unwrap();
        assert!(value["envelope_id"].is_string());
        ready(()).await;
        Ok(())
    }

    async fn send_binary(&mut self, _: Vec<u8>) -> Result<(), SocketError> {
        panic!("a session sends text alone")
    }

    async fn receive(&mut self) -> Result<Received, SocketError> {
        let next = self.0.lock().unwrap().pop_front();
        let Some(frame) = next else {
            return pending().await;
        };
        Ok(frame.map_or(Received::Closed(None), Received::Text))
    }

    async fn ping(&mut self) -> Result<bool, SocketError> {
        ready(Ok(false)).await
    }

    async fn close(&mut self, code: u16) {
        assert_eq!(code, CLOSE);
        ready(()).await;
    }
}

/// An `Http` that answers every request for a connection with an address.
struct Opens;

impl Http for Opens {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        assert!(!format!("{request:?}").contains("fuzz-token"));
        let body = r#"{"ok": true, "url": "wss://wss-primary.slack.com/link/?ticket=t-1"}"#;
        ready(Ok(Response::new(200, Headers::new(), body))).await
    }
}

/// The turns a driven session takes beyond those its frames ask for.
const SPARE: usize = 16;

/// The most turns a driven session takes, however many frames it receives.
const MOST: usize = 256;

/// The session of `draws` carried by a driver over sockets that receive
/// `frames`, acknowledging each envelope, for a day of fake time at most.
///
/// Once the frames are spent every turn is one more connection lost to
/// silence, so it takes two turns for each frame and `SPARE` beyond them,
/// which lets the wait between connections grow to its longest.
fn driven(draws: Vec<u8>, limits: Limits, frames: VecDeque<Option<String>>) {
    let turns = frames
        .len()
        .saturating_mul(2)
        .saturating_add(SPARE)
        .min(MOST);
    let settings = Settings::new().limits(limits);
    let session = Session::new(Secret::new("fuzz-token"), settings, FakeRandom::of(draws))
        .expect("the token is one a header carries");
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let sockets = Frames(Arc::new(Mutex::new(frames)));
    let mut driven = Driven::new(session, sockets, Opens, &clock, &timer);
    let run = async {
        for _ in 0..turns {
            match driven.next().await {
                Ok(Event::Envelope(envelope)) => {
                    let acknowledged = driven.acknowledge(envelope.id(), None).await;
                    assert!(acknowledged.is_ok(), "{acknowledged:?}");
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    };
    let day = timer.sleep(Duration::from_secs(24 * 60 * 60));
    timer
        .ran(first(run, day))
        .expect("a run ends within its day");
}

#[derive(Debug, Arbitrary)]
enum Answer {
    Unanswered(u8),
    Status(u16, Vec<(String, String)>, Vec<u8>),
    /// An answer as Slack writes one, with the fuzzer's word for `ok`, its
    /// address and its error.
    Written {
        ok: bool,
        url: String,
        error: String,
    },
}

#[derive(Debug, Arbitrary)]
enum Step {
    Start,
    Answered(Answer),
    /// A frame over the connection of this number, counted from the
    /// newest the session opened, which is 0.
    Frame(u8, String),
    /// The end of the connection of this number, with this close code.
    Closed(u8, Option<u16>),
    Tick,
    Acknowledge(String, Option<String>),
    Stop,
}

#[derive(Debug, Arbitrary)]
struct Input {
    draws: Vec<u8>,
    bytes: u16,
    depth: u8,
    steps: Vec<(u16, Step)>,
}

fn answer(answer: Answer) -> Result<Response, HttpError> {
    match answer {
        Answer::Unanswered(kind) => {
            let kind = match kind % 5 {
                0 => UnansweredKind::Refused,
                1 => UnansweredKind::Unconnected,
                2 => UnansweredKind::Broken,
                3 => UnansweredKind::Unsendable,
                _ => UnansweredKind::TimedOut,
            };
            Err(HttpError::new(kind, &SecretText::plain(API), "fuzzed"))
        }
        Answer::Status(status, headers, body) => {
            Ok(Response::new(status, Headers::received(headers), body))
        }
        Answer::Written { ok, url, error } => {
            let body = serde_json::json!({ "ok": ok, "url": url, "error": error });
            Ok(Response::new(200, Headers::new(), body.to_string()))
        }
    }
}

/// Whether `text` is JSON, read for its form alone. `serde_json` reads no
/// number too large for a float into a value, and such a number is JSON as
/// RFC 8259 writes it, so nothing is read into one.
fn is_json(text: &str) -> bool {
    serde_json::from_str::<IgnoredAny>(text).is_ok()
}

fuzz_target!(|input: Input| {
    let frames = input
        .steps
        .iter()
        .filter_map(|(_, step)| match step {
            Step::Frame(_, frame) => Some(Some(frame.clone())),
            Step::Closed(..) => Some(None),
            _ => None,
        })
        .collect();
    let limits = Limits::default()
        .bytes(usize::from(input.bytes))
        .depth(usize::from(input.depth % 100));
    driven(input.draws.clone(), limits, frames);
    let mut session = Session::new(
        Secret::new("fuzz-token"),
        Settings::new().limits(limits),
        FakeRandom::of(input.draws),
    )
    .expect("the token is one a header carries");
    let mut now = Timestamp::UNIX_EPOCH;
    let mut stopped = false;
    let mut newest = 0_u64;
    let mut open: Vec<u64> = Vec::new();
    let link = |back: u8, newest: u64| Link::new(newest.saturating_sub(u64::from(back % 3)));
    for (passed, step) in input.steps {
        now = now
            .checked_add(Duration::from_millis(u64::from(passed)))
            .unwrap_or(now);
        let mut acknowledged = None;
        let effects = match step {
            Step::Start => session.start(),
            Step::Answered(answered) => session.answered(now, &answer(answered)),
            Step::Frame(back, frame) => {
                let deadline = session.deadline();
                match session.received(now, link(back, newest), &frame) {
                    Ok(effects) => effects,
                    Err(_) => {
                        assert_eq!(
                            session.deadline(),
                            deadline,
                            "a refused frame changes nothing"
                        );
                        Vec::new()
                    }
                }
            }
            Step::Closed(back, code) => {
                let link = link(back, newest);
                open.retain(|open| *open != link.get());
                session.closed(now, link, code)
            }
            Step::Tick => session.tick(now),
            Step::Acknowledge(id, payload) => match session.acknowledge(&id, payload.as_deref()) {
                Ok(effects) => {
                    acknowledged = Some(id);
                    effects
                }
                Err(error) => {
                    assert!(["not_ready", "bad_payload"].contains(&error.kind()));
                    Vec::new()
                }
            },
            Step::Stop => {
                let effects = session.stop();
                stopped = true;
                for effect in &effects {
                    let Effect::Close { link, code } = effect else {
                        panic!("a stop did {effect:?}");
                    };
                    assert_eq!(*code, CLOSE);
                    assert!(open.contains(&link.get()), "{link:?} was not open");
                }
                assert_eq!(session.deadline(), None);
                continue;
            }
        };
        if stopped {
            assert!(effects.is_empty(), "a stopped session did {effects:?}");
            assert_eq!(session.deadline(), None);
        }
        for effect in &effects {
            match effect {
                Effect::Open(request) => {
                    assert!(!format!("{request:?}").contains("fuzz-token"));
                }
                Effect::Connect { link, address } => {
                    assert_eq!(link.get(), newest + 1, "links are numbered in turn");
                    newest = link.get();
                    open.push(newest);
                    assert!(open.len() <= 2, "{open:?}");
                    let url = lunarlight_url::Url::parse(&address.expose()).unwrap();
                    assert_eq!(url.scheme(), "wss");
                    // A name with its root dot is the same host.
                    let host = url.host_str().unwrap_or_default().trim_end_matches('.');
                    assert!(
                        host == "slack.com" || host.ends_with(".slack.com"),
                        "{host}"
                    );
                    if url.query().is_some_and(|query| !query.is_empty()) {
                        assert!(address.to_string().ends_with("?[REDACTED]"));
                    }
                }
                Effect::Send { link, frame } => {
                    assert!(open.contains(&link.get()), "{link:?} is not open");
                    let value: serde_json::Value = serde_json::from_str(&frame.expose()).unwrap();
                    assert_eq!(value["envelope_id"].as_str(), acknowledged.as_deref());
                }
                Effect::Close { link, code } => {
                    assert_eq!(*code, CLOSE);
                    assert!(open.contains(&link.get()), "{link:?} was not open");
                    open.retain(|open| *open != link.get());
                }
                Effect::Envelope(envelope) => {
                    assert!(
                        is_json(envelope.payload()),
                        "the payload is JSON as Slack wrote it"
                    );
                }
                Effect::Lost { link, cause, wait } => {
                    assert!(link.is_none_or(|link| link.get() <= newest), "{link:?}");
                    // A socket's own failure is the driver's to say.
                    assert!(
                        ![
                            "unopened",
                            "broke_off",
                            "silent",
                            "unacknowledged",
                            "invalid"
                        ]
                        .contains(&cause.kind()),
                        "{cause:?}"
                    );
                    assert!(session.deadline().is_some(), "it waits {wait:?}");
                }
                Effect::Stop(_) => stopped = true,
                _ => {}
            }
        }
    }
});

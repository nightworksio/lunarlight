//! `lunarlight_gateway::discord::Session` reads any frame, any close and any
//! time handed to it in any order without stopping the process, and holds
//! to what it promises whatever it was handed: every frame it sends is one
//! JSON object with an opcode, within Discord's size; it closes only with
//! the code that resumes or the one that ends the session; it connects only
//! to the gateway or under its domains; a frame it refuses leaves it as it
//! was; and once stopped it does nothing more.
//!
//! The same session carried by `discord::Driven` over sockets that receive
//! the same frames and closes ends within its time, sends only JSON with an
//! opcode, closes only with those two codes, and opens only those places.
//!
//! The frames, the closes, the times, the draws and what the caller sends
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
use lunarlight_gateway::discord::{
    Driven, ENDING_CLOSE, Effect, Identify, MOST_PAYLOAD_BYTES, RESUMING_CLOSE, Session, Settings,
};
use lunarlight_http::HttpError;
use lunarlight_port::first;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket, WebSockets};
use lunarlight_testkit::{FakeClock, FakeRandom, FakeTimer};
use serde::de::IgnoredAny;

/// What the sockets of a driven session receive, in turn across them.
#[derive(Clone, Default)]
struct Heard(Arc<Mutex<VecDeque<Received>>>);

impl WebSockets for Heard {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, HttpError> {
        assert!(connectable(&handshake.url.expose()));
        Ok(Box::new(self.clone()))
    }
}

impl WebSocket for Heard {
    async fn send(&mut self, frame: SecretText) -> Result<(), HttpError> {
        assert!(!frame.to_string().contains("fuzz-token"));
        let value: serde_json::Value = serde_json::from_str(&frame.expose()).unwrap();
        assert!(value["op"].is_u64());
        ready(()).await;
        Ok(())
    }

    async fn send_binary(&mut self, _: Vec<u8>) -> Result<(), HttpError> {
        panic!("a session sends text alone")
    }

    async fn receive(&mut self) -> Result<Received, HttpError> {
        let next = self.0.lock().unwrap().pop_front();
        match next {
            Some(received) => Ok(received),
            None => pending().await,
        }
    }

    async fn ping(&mut self) -> Result<bool, HttpError> {
        ready(Ok(true)).await
    }

    async fn close(&mut self, code: u16) {
        assert!([RESUMING_CLOSE, ENDING_CLOSE].contains(&code));
        ready(()).await;
    }
}

/// The session of `draws` carried by a driver over sockets that receive
/// `heard`, for a day of fake time at most.
fn driven(draws: Vec<u8>, limits: Limits, heard: VecDeque<Received>) {
    let identify = Identify::new(1 << 9).properties("linux", "fuzz", "fuzz");
    let settings = Settings::new().limits(limits);
    let session = Session::new(
        Secret::new("fuzz-token"),
        identify,
        settings,
        FakeRandom::of(draws),
    );
    let clock = FakeClock::default();
    let timer = FakeTimer::new(&clock);
    let sockets = Heard(Arc::new(Mutex::new(heard)));
    let mut driven = Driven::new(session, sockets, &clock, &timer);
    let run = async {
        for _ in 0..256 {
            if driven.next().await.is_err() {
                break;
            }
        }
    };
    let day = timer.sleep(Duration::from_secs(24 * 60 * 60));
    timer
        .ran(first(run, day))
        .expect("a run ends within its day");
}

#[derive(Debug, Arbitrary)]
enum Step {
    Start,
    Frame(String),
    /// A frame as Discord writes one, with the fuzzer's opcode, sequence,
    /// name and data, so the session goes past the reader.
    Written {
        op: u8,
        s: Option<u16>,
        t: Option<String>,
        d: String,
    },
    Closed(Option<u16>),
    Tick,
    Send(u8, String),
    Stop,
}

#[derive(Debug, Arbitrary)]
struct Input {
    draws: Vec<u8>,
    bytes: u16,
    depth: u8,
    steps: Vec<(u16, Step)>,
}

/// Whether `url` is one a session may connect to.
fn connectable(url: &str) -> bool {
    url == "wss://gateway.discord.gg/?v=10&encoding=json"
        || lunarlight_url::Url::parse(url).is_ok_and(|url| {
            url.scheme() == "wss"
                && url.query() == Some("v=10&encoding=json")
                && url.host_str().is_some_and(|host| {
                    // A name with its root dot is the same host.
                    let host = host.trim_end_matches('.');
                    host == "discord.gg" || host.ends_with(".discord.gg")
                })
        })
}

/// Whether `text` is JSON, read for its form alone. `serde_json` reads no
/// number too large for a float into a value, and such a number is JSON as
/// RFC 8259 writes it, so nothing is read into one.
fn is_json(text: &str) -> bool {
    serde_json::from_str::<IgnoredAny>(text).is_ok()
}

fuzz_target!(|input: Input| {
    let heard = input
        .steps
        .iter()
        .filter_map(|(_, step)| match step {
            Step::Frame(frame) => Some(Received::Text(frame.clone())),
            Step::Written { op, d, .. } => Some(Received::Binary(format!("{op}{d}").into_bytes())),
            Step::Closed(code) => Some(Received::Closed(*code)),
            Step::Tick => Some(Received::Heard),
            _ => None,
        })
        .collect();
    // Below the depth serde_json reads, which the data is held to here.
    let limits = Limits::default()
        .bytes(usize::from(input.bytes))
        .depth(usize::from(input.depth % 100));
    driven(input.draws.clone(), limits, heard);
    let mut session = Session::new(
        Secret::new("fuzz-token"),
        Identify::new(1),
        Settings::new().limits(limits),
        FakeRandom::of(input.draws),
    );
    let mut now = Timestamp::UNIX_EPOCH;
    let mut stopped = false;
    for (passed, step) in input.steps {
        now = now
            .checked_add(Duration::from_millis(u64::from(passed)))
            .unwrap_or(now);
        let effects = match step {
            Step::Start => session.start(now),
            Step::Frame(frame) => {
                let sequence = session.sequence();
                match session.received(now, &frame) {
                    Ok(effects) => effects,
                    Err(_) => {
                        assert_eq!(
                            session.sequence(),
                            sequence,
                            "a refused frame changes nothing"
                        );
                        Vec::new()
                    }
                }
            }
            Step::Written { op, s, t, d } => {
                let s = s.map_or_else(|| "null".to_owned(), |s| s.to_string());
                let t = t.map_or_else(|| "null".to_owned(), |t| serde_json::to_string(&t).unwrap());
                let frame = format!(r#"{{"op":{op},"s":{s},"t":{t},"d":{d}}}"#);
                session.received(now, &frame).unwrap_or_default()
            }
            Step::Closed(code) => session.closed(now, code),
            Step::Tick => session.tick(now),
            Step::Send(op, data) => match session.send(now, op, &data) {
                Ok(effects) => {
                    assert!(!matches!(op, 1 | 2 | 6));
                    effects
                }
                Err(error) => {
                    let kinds = [
                        "not_ready",
                        "reserved",
                        "bad_payload",
                        "oversized",
                        "limited",
                    ];
                    assert!(kinds.contains(&error.kind()), "{error}");
                    Vec::new()
                }
            },
            Step::Stop => {
                let effects = session.stop();
                stopped = true;
                assert!(
                    effects
                        .iter()
                        .all(|effect| *effect == Effect::Close(ENDING_CLOSE))
                );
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
                Effect::Send(frame) => {
                    let text = frame.expose();
                    assert!(text.len() <= MOST_PAYLOAD_BYTES || text.starts_with("{\"op\":2"));
                    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
                    assert!(value["op"].is_u64(), "{}", text.as_str());
                    assert!(!frame.to_string().contains("fuzz-token"));
                }
                Effect::Close(code) => assert!([RESUMING_CLOSE, ENDING_CLOSE].contains(code)),
                Effect::Connect(url) => assert!(connectable(url), "{url}"),
                Effect::Dispatch(dispatch) => {
                    assert!(
                        is_json(dispatch.data()),
                        "the data is JSON as Discord wrote it"
                    );
                }
                Effect::Lost { cause, wait } => {
                    // A socket's own failure is the driver's to say, and
                    // Slack's answers are Slack's.
                    assert!(
                        ![
                            "unopened",
                            "broke_off",
                            "silent",
                            "unanswered",
                            "unaddressed"
                        ]
                        .contains(&cause.kind()),
                        "{cause:?}"
                    );
                    assert_eq!(
                        session.deadline(),
                        Some(now.checked_add(*wait).unwrap()),
                        "it connects again once the wait is over"
                    );
                }
                Effect::Stop(_) => stopped = true,
                _ => {}
            }
        }
    }
});

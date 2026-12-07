//! `lunarlight_gateway::slack::Session` reads any answer to its request for
//! a connection, any frame, any close and any time handed to it in any
//! order without stopping the process, and holds to what it promises
//! whatever it was handed: it connects only under its domains, with the
//! ticket kept secret; every frame it sends is one JSON object that names
//! the envelope it acknowledges; it closes only with its one code; a frame
//! it refuses leaves it as it was; and once stopped it does nothing more.
//!
//! The answers, the frames, the times, the draws and the acknowledgements
//! are all the fuzzer's. The limits are small, so every bound is reached.

#![no_main]

use std::time::Duration;

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_gateway::Limits;
use lunarlight_gateway::slack::{API, CLOSE, Effect, Session, Settings};
use lunarlight_http::{Headers, HttpError, Response, UnansweredKind};
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::{Secret, SecretText};

/// Draws from the fuzzer's bytes, and none once they run out.
struct Drawn(std::sync::Mutex<Vec<u8>>);

impl Random for Drawn {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let mut left = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if left.len() < bytes.len() {
            return Err(RandomError::Unavailable {
                detail: "the fuzzer's draws ran out".to_owned(),
            });
        }
        let rest = left.split_off(bytes.len());
        bytes.copy_from_slice(&left);
        *left = rest;
        Ok(())
    }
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
    Frame(String),
    Closed,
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
            let kind = match kind % 4 {
                0 => UnansweredKind::Refused,
                1 => UnansweredKind::Unconnected,
                2 => UnansweredKind::Broken,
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

fuzz_target!(|input: Input| {
    let limits = Limits::new(usize::from(input.bytes), usize::from(input.depth % 100));
    let mut session = Session::new(
        Secret::new("fuzz-token"),
        Settings::new().limits(limits),
        Drawn(std::sync::Mutex::new(input.draws)),
    );
    let mut now = Timestamp::UNIX_EPOCH;
    let mut stopped = false;
    for (passed, step) in input.steps {
        now = now
            .checked_add(Duration::from_millis(u64::from(passed)))
            .unwrap_or(now);
        let mut acknowledged = None;
        let effects = match step {
            Step::Start => session.start(),
            Step::Answered(answered) => session.answered(now, &answer(answered)),
            Step::Frame(frame) => {
                let deadline = session.deadline();
                match session.received(now, &frame) {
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
            Step::Closed => session.closed(now),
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
                assert!(effects.iter().all(|effect| *effect == Effect::Close(CLOSE)));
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
                Effect::Connect(address) => {
                    let url = url::Url::parse(&address.expose()).unwrap();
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
                Effect::Send(frame) => {
                    let value: serde_json::Value = serde_json::from_str(&frame.expose()).unwrap();
                    assert_eq!(value["envelope_id"].as_str(), acknowledged.as_deref());
                }
                Effect::Close(code) => assert_eq!(*code, CLOSE),
                Effect::Envelope(envelope) => {
                    let payload: Result<serde_json::Value, _> =
                        serde_json::from_str(envelope.payload());
                    assert!(payload.is_ok(), "the payload is JSON as Slack wrote it");
                }
                Effect::Stop(_) => stopped = true,
                _ => {}
            }
        }
    }
});

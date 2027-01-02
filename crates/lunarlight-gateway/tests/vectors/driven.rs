//! The cases of `vectors/gateway/driven/`: a session carried by its
//! platform's `Driven` over scripted sockets, and for Slack a scripted
//! `Http`, on a clock that moves only as the driver waits.
//!
//! `input` is `{ "settings", "draws", "until_ms", "sockets" }`, the first
//! two as a session case's, and may have `silence_ms`, how long a socket is
//! silent before it is pinged, 30 seconds where absent and never where 0;
//! and for Slack
//! `answers`, what each request for a connection comes to, in turn, each as
//! a session case's `answer`, and `acknowledge`, whether each envelope is
//! acknowledged as it is handed over. The driver is asked for its next
//! event until it stops or `until_ms` has passed.
//!
//! `sockets` are the openings scripted, in turn for each URL: `{ "url" }`
//! and `fails`, an unanswered kind, `silent` (`true`), an opening that
//! never ends, or `script`, the other side of the socket as steps in order:
//! `{ "text" }`, a text message, at once or at `at_ms`; `{ "binary" }`, a
//! binary one, a list of bytes; `{ "heard": true }`, a ping or a pong;
//! `{ "closed" }`, a close with a code or `null`; `{ "expects" }`, the text
//! message sent next, its token as itself; `{ "pings" }`, a ping sent next
//! and whether the socket could send it; `{ "silent": true }`, nothing ever
//! again; and `{ "breaks" }`, a receive or a send failing as the kind it
//! names.
//!
//! `expect` is `{ "ok": { "events", "transcript", "most", "ended_ms",
//! "finished" } }`: each event the driver answered with, with its `at_ms`
//! and one key more, `dispatch` (the event's name), `hello` (how many
//! connections Slack said the app holds), `envelope` (its id),
//! `unreadable` (the kind), `lost` or `stop` (each as an effect's, a
//! `lost` with the causes only a driver sees too: `unopened` and
//! `broke_off`, each with `unanswered`, the kind of the socket's failure,
//! and `silent`); what was done over
//! the sockets, `open` and the URL without its query, `T: …` with tokens
//! redacted, `B: n bytes`, `PING` and `CLOSE` with its code; the longest
//! message each opening reads; when it ended; and whether every script was
//! kept to.

use std::future::Future;
use std::time::Duration;

use lunarlight_clock::{Clock as _, Timer as _};
use lunarlight_gateway::{Error, discord, slack};
use lunarlight_http::{Method, UnansweredKind};
use lunarlight_port::{Raced, first};
use lunarlight_socket::Received;
use lunarlight_testkit::{
    ScriptedHttp, ScriptedWebSocket, ScriptedWebSockets, StoppedClock, StoppedTimer,
};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::{
    Answer, Settings, at, discord_made, lost, present, slack_answer, slack_made, stopped,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Driving {
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    draws: Vec<u16>,
    silence_ms: Option<u64>,
    until_ms: u64,
    sockets: Vec<Opening>,
    #[serde(default)]
    answers: Vec<Answer>,
    #[serde(default)]
    acknowledge: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opening {
    url: String,
    fails: Option<String>,
    #[serde(default)]
    silent: bool,
    #[serde(default)]
    script: Vec<Act>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Act {
    text: Option<String>,
    at_ms: Option<u64>,
    binary: Option<Vec<u8>>,
    #[serde(default)]
    heard: bool,
    #[serde(default, deserialize_with = "present")]
    closed: Option<Json>,
    expects: Option<String>,
    pings: Option<bool>,
    #[serde(default)]
    silent: bool,
    breaks: Option<String>,
}

fn unanswered(name: &str) -> UnansweredKind {
    UnansweredKind::ALL
        .into_iter()
        .find(|kind| kind.name() == name)
        .unwrap_or_else(|| panic!("no unanswered kind {name}"))
}

/// The other side of a socket, as `acts` script it, on `timer`.
fn script(acts: Vec<Act>, timer: &StoppedTimer) -> ScriptedWebSocket {
    acts.into_iter()
        .fold(ScriptedWebSocket::default(), |socket, act| {
            let received = match &act {
                Act {
                    text: Some(text), ..
                } => Some(Received::Text(text.clone())),
                Act {
                    binary: Some(bytes),
                    ..
                } => Some(Received::Binary(bytes.clone())),
                Act { heard: true, .. } => Some(Received::Heard),
                Act {
                    closed: Some(code), ..
                } => Some(Received::Closed(
                    code.as_u64().map(|code| u16::try_from(code).unwrap()),
                )),
                _ => None,
            };
            match (received, act) {
                (
                    Some(received),
                    Act {
                        at_ms: Some(at), ..
                    },
                ) => socket.receives_at(received, Duration::from_millis(at), timer),
                (Some(received), _) => socket.receives(received),
                (
                    None,
                    Act {
                        expects: Some(text),
                        ..
                    },
                ) => socket.expects(&text),
                (
                    None,
                    Act {
                        pings: Some(could), ..
                    },
                ) => socket.pings(could),
                (None, Act { silent: true, .. }) => socket.silent(),
                (
                    None,
                    Act {
                        breaks: Some(kind), ..
                    },
                ) => socket.breaks(unanswered(&kind)),
                _ => panic!("a step of a socket the runner does not know"),
            }
        })
}

fn sockets(openings: Vec<Opening>, timer: &StoppedTimer) -> ScriptedWebSockets {
    openings
        .into_iter()
        .fold(ScriptedWebSockets::default(), |sockets, opening| {
            match (opening.fails, opening.silent) {
                (Some(kind), _) => sockets.failing(opening.url, unanswered(&kind)),
                (None, true) => sockets.silent(opening.url),
                (None, false) => sockets.opening(opening.url, script(opening.script, timer)),
            }
        })
}

/// What a driver was asked: each event, until it stopped or the time ran
/// out.
struct Run {
    clock: StoppedClock,
    timer: StoppedTimer,
    until: Duration,
    events: Vec<Json>,
}

impl Run {
    fn passed(&self) -> Duration {
        let passed = self.clock.now().duration_since(at(0));
        Duration::try_from(passed).unwrap()
    }

    /// What `work` answers, where it does before the run's time is out.
    fn within<F: Future>(&self, work: F) -> Option<F::Output> {
        let left = self.until.saturating_sub(self.passed());
        match self.timer.ran(first(work, self.timer.sleep(left))).unwrap() {
            Raced::One(answer) => Some(answer),
            Raced::Other(()) => None,
        }
    }

    fn note(&mut self, key: &str, value: Json) {
        let at_ms = u64::try_from(self.passed().as_millis()).unwrap();
        let mut event = serde_json::Map::new();
        event.insert("at_ms".to_owned(), json!(at_ms));
        event.insert(key.to_owned(), value);
        self.events.push(Json::Object(event));
    }

    /// Notes `stop`.
    fn stopped(&mut self, stop: &Error) {
        let shown = stopped(stop);
        self.note("stop", shown["stop"].clone());
    }
}

pub(crate) fn answer(platform: &str, input: Json) -> Json {
    let input: Driving = serde_json::from_value(input).unwrap();
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let opened = sockets(input.sockets, &timer);
    let silence = input
        .silence_ms
        .map_or(lunarlight_gateway::SILENCE, Duration::from_millis);
    let mut run = Run {
        clock: clock.clone(),
        timer: timer.clone(),
        until: Duration::from_millis(input.until_ms),
        events: Vec::new(),
    };
    let mut http = ScriptedHttp::default();
    match platform {
        "discord" => {
            let session = discord_made(&input.settings, &input.draws);
            let mut driven =
                discord::Driven::new(session, &opened, &clock, &timer).silence(silence);
            while let Some(next) = run.within(driven.next()) {
                match next {
                    Ok(discord::Event::Dispatch(dispatch)) => {
                        run.note("dispatch", json!(dispatch.name()));
                    }
                    Ok(discord::Event::Unreadable(error)) => {
                        run.note("unreadable", json!(error.kind()));
                    }
                    Ok(discord::Event::Lost { cause, wait }) => {
                        run.note("lost", lost(&cause, wait));
                    }
                    Ok(other) => panic!("an event the runner does not know: {other:?}"),
                    Err(stop) => {
                        run.stopped(&stop);
                        break;
                    }
                }
            }
        }
        "slack" => {
            let session = slack_made(&input.settings, &input.draws).unwrap();
            let url = session.opening().url;
            for answer in &input.answers {
                http = match slack_answer(answer) {
                    Ok(response) => http.answering(Method::Post, url.clone(), response),
                    Err(error) => http.failing(Method::Post, url.clone(), error.unanswered()),
                };
            }
            let mut driven =
                slack::Driven::new(session, &opened, &http, &clock, &timer).silence(silence);
            while let Some(next) = run.within(driven.next()) {
                match next {
                    Ok(slack::Event::Hello { connections }) => {
                        run.note("hello", json!(connections));
                    }
                    Ok(slack::Event::Envelope(envelope)) => {
                        run.note("envelope", json!(envelope.id()));
                        if input.acknowledge {
                            let acknowledged = run.within(driven.acknowledge(envelope.id(), None));
                            assert!(
                                acknowledged.is_some(),
                                "an acknowledgement waits for nothing"
                            );
                        }
                    }
                    Ok(slack::Event::Unreadable(error)) => {
                        run.note("unreadable", json!(error.kind()));
                    }
                    Ok(slack::Event::Lost { link, cause, wait }) => {
                        let mut shown = lost(&cause, wait);
                        shown["link"] = json!(link.map(slack::Link::get));
                        run.note("lost", shown);
                    }
                    Ok(other) => panic!("an event the runner does not know: {other:?}"),
                    Err(stop) => {
                        run.stopped(&stop);
                        break;
                    }
                }
            }
        }
        other => panic!("no platform {other}"),
    }
    let most: Vec<usize> = opened
        .opened()
        .iter()
        .map(|handshake| handshake.most)
        .collect();
    let finished = opened.finish().is_ok() && http.finish().is_ok();
    json!({ "ok": {
        "events": run.events,
        "transcript": opened.transcript(),
        "most": most,
        "ended_ms": u64::try_from(run.passed().as_millis()).unwrap(),
        "finished": finished,
    }})
}

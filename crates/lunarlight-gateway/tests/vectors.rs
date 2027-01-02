//! The shared vectors of `vectors/gateway/`, run through this crate.
//!
//! Each case is one session, scripted: what it is handed, step by step, and
//! what it answers to each step, with when it next wants the time. They
//! hold how a session greets, beats, resumes, waits and stops on Discord's
//! Gateway and on Slack's Socket Mode.
//!
//! # The shapes
//!
//! Every time is in whole milliseconds, counted from the moment the session
//! was made, on a clock that only the steps move. `input` is
//! `{ "settings", "draws", "steps" }`:
//!
//! - `draws`, a list of numbers from 0 to 65535, each taken in turn where
//!   the session draws one; a source of random bytes gives a draw as two
//!   bytes read big-endian. Once they run out, a draw cannot be made, and
//!   the wait it would spread is not moved. None where absent.
//! - `settings`, an object, each of whose keys may be left out for its
//!   default: `token` (`discord-bot-token` and `slack-app-token`),
//!   `domains`, a list of host names, `backoff`,
//!   `{ "first_ms", "longest_ms", "jitter" }`, one second to a minute
//!   jittered where absent, `hello_ms`, how long a connection may go
//!   ungreeted, 20 seconds for Discord and 10 for Slack where absent, and
//!   `limits`, `{ "bytes", "depth" }`, 4 MiB and 128 where absent. For Discord also `intents` (0), `os`, `browser` and
//!   `device` (each `test`), `shard`, `[id, count]`, `gateway`, a URL,
//!   and `resume_from`, `{ "session_id", "sequence", "url" }`, the session
//!   another process left, which the session takes up, the URL `null`
//!   where there is none, and `caller_waits` (`true`), which leaves the
//!   wait before it connects again to the caller;
//!   for Slack also `api`, a URL, `agent`, the `User-Agent` the request
//!   for a connection names, none where absent, `renew_before_ms`, how
//!   long before a connection ends the next is asked for, five minutes
//!   where absent, and `lasts_at_most_ms`, how long a connection is held at
//!   most, an hour where absent.
//! - `steps`, a list of objects, each with `at_ms` and one key more that
//!   says what the session is handed: `start`, `tick` and `stop` (each
//!   `true`), `frame`, a text frame received, as text, and `closed`, the
//!   end of the connection. For Discord `closed` is a close code or `null`
//!   for a connection lost with none, `send` is
//!   `{ "op", "d" }`, a payload the caller sends, `suspend` (`true`) ends
//!   the session here and keeps it on Discord's side, and `resumable`
//!   (`true`) asks what another session needs to take it up, and
//!   `standing` (`true`) asks how often it beats and whether Discord took
//!   it up. For Slack `closed` is
//!   `true` for a connection lost with no close code, or the code it closed
//!   with, and a step with `frame` or `closed` may name the connection
//!   it concerns by its number as `link`, the last one the session opened
//!   where it names none; `answer` is what the request for a connection
//!   came to,
//!   `{ "status", "headers", "body" }` with the headers a list of
//!   `[name, value]` pairs, none and an empty body where absent, or
//!   `{ "unanswered": <kind> }` (`unsendable`, `refused`, `unconnected`,
//!   `broken`, `timed_out`), and `acknowledge` is `{ "envelope_id", "payload" }`,
//!   the payload a JSON value or absent.
//!
//! `expect` is `{ "ok": [<answer>, …] }`, an answer for each step, or
//! `{ "error": <kind> }` where the session is not made: `bad_token`, a
//! Slack app-level token its header cannot carry as it is written, or
//! `bad_agent`, a `User-Agent` its header cannot carry. An
//! answer is
//! `{ "out": [<effect>, …], "deadline_ms": <n> | null }`, or, where the
//! step is refused, `{ "error": <kind>, "deadline_ms": <n> | null }`, or,
//! for `resumable`, `{ "resumable": { "session_id", "sequence", "url" } |
//! null, "deadline_ms": <n> | null }`, or, for `standing`,
//! `{ "standing": { "beat_ms": <n> | null, "taken_up": <bool> },
//! "deadline_ms": <n> | null }`.
//! `deadline_ms` is when the session next wants the time, after the step.
//! An effect is an object with one key:
//!
//! - `connect`, the address to open a WebSocket at, its ticket included,
//!   and for Slack `{ "link", "url" }`, the connection's number and the
//!   address;
//! - `send`, the frame to send, as a JSON value, its token included, and
//!   for Slack `{ "link", "frame" }`;
//! - `close`, the close code to close the connection with, and for Slack
//!   `{ "link", "code" }`;
//! - `lost`, `{ "cause", "wait_ms" }`, a connection lost, or for Slack one
//!   asked for and not had, with the wait before the next: `code` (a close
//!   code or `null`) where the cause is `closed`, and `status` and `said`
//!   (a code or `null`) where it is `unaddressed`, Slack's answer without
//!   an address; and for Slack `link`, the connection's number, `null`
//!   where none was had. A cause is one of `closed`, `ungreeted`,
//!   `unacknowledged`, `asked`, `invalid`, `unanswered` (with `unanswered`,
//!   the kind of what went unanswered) and `unaddressed`;
//! - `stop`, `{ "kind" }` with `code` where Discord closed the connection,
//!   and `status` and `said` where Slack refused, each only where it is;
//! - for Discord, `dispatch`, `{ "name", "sequence", "data" }`, the data as
//!   a JSON value and the sequence `null` where Discord gave none;
//! - for Slack, `open`, the request, `{ "method", "url", "headers" }` with
//!   the headers a list of `[name, value]` pairs in their order, its token
//!   included; `hello`, `{ "connections" }`; and `envelope`,
//!   `{ "id", "kind", "payload", "accepts_response_payload",
//!   "retry_attempt", "retry_reason" }`, the payload as a JSON value and
//!   the reason `null` where Slack gave none.
//!
//! # Driven sessions
//!
//! A case under `driven/discord/` or `driven/slack/` is a session carried
//! by its platform's `Driven` over scripted sockets, on a fake clock, as
//! the head of `vectors/driven.rs` says.
//!
//! Error kinds: `unreadable`, `too_large`, `too_deep`, `repeated`,
//! `malformed`, `closed`, `disabled`, `refused`, `unreachable`, `outside`,
//! `bad_url`, `not_ready`, `bad_payload`, `oversized`, `reserved` and
//! `limited`.

/// The cases of `driven/`.
#[cfg(test)]
#[path = "vectors/driven.rs"]
mod driven;

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_gateway::{Backoff, Error, Limits, Lost, discord, slack};
    use lunarlight_http::{Headers, HostName, HttpError, Response, UnansweredKind};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_socket::SocketError;
    use lunarlight_testkit::FakeRandom;
    use lunarlight_testkit::vectors::{Bounds, Vector};
    use lunarlight_withheld::Quoted;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        #[serde(default)]
        settings: Settings,
        #[serde(default)]
        draws: Vec<u16>,
        steps: Vec<Step>,
    }

    #[derive(Default, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct Settings {
        token: Option<String>,
        domains: Option<Vec<String>>,
        backoff: Option<Waits>,
        hello_ms: Option<u64>,
        renew_before_ms: Option<u64>,
        lasts_at_most_ms: Option<u64>,
        limits: Option<Bounds>,
        intents: Option<u64>,
        os: Option<String>,
        browser: Option<String>,
        device: Option<String>,
        shard: Option<[u32; 2]>,
        gateway: Option<String>,
        resume_from: Option<Resumed>,
        caller_waits: Option<bool>,
        api: Option<String>,
        agent: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Waits {
        first_ms: u64,
        longest_ms: u64,
        jitter: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Resumed {
        session_id: String,
        sequence: u64,
        url: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Step {
        at_ms: i64,
        start: Option<bool>,
        tick: Option<bool>,
        stop: Option<bool>,
        suspend: Option<bool>,
        resumable: Option<bool>,
        standing: Option<bool>,
        frame: Option<String>,
        #[serde(default, deserialize_with = "present")]
        closed: Option<Json>,
        send: Option<Sent>,
        answer: Option<Answer>,
        acknowledge: Option<Acknowledged>,
        link: Option<u64>,
    }

    /// A key that is there, `null` included, as distinct from one that is
    /// not.
    pub(crate) fn present<'de, D: serde::Deserializer<'de>>(
        reader: D,
    ) -> Result<Option<Json>, D::Error> {
        Json::deserialize(reader).map(Some)
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Sent {
        op: u8,
        d: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct Answer {
        status: Option<u16>,
        #[serde(default)]
        headers: Vec<(String, String)>,
        #[serde(default)]
        body: String,
        unanswered: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Acknowledged {
        envelope_id: String,
        payload: Option<Json>,
    }

    pub(crate) fn at(millis: i64) -> Timestamp {
        Timestamp::from_millisecond(millis).unwrap()
    }

    fn since(deadline: Option<Timestamp>) -> Json {
        deadline.map_or(Json::Null, |deadline| json!(deadline.as_millisecond()))
    }

    fn random(draws: &[u16]) -> FakeRandom {
        FakeRandom::of(
            draws
                .iter()
                .flat_map(|draw| draw.to_be_bytes())
                .collect::<Vec<u8>>(),
        )
    }

    fn backoff(settings: &Settings) -> Backoff {
        settings
            .backoff
            .as_ref()
            .map_or(Backoff::STANDARD, |waits| Backoff {
                first: Duration::from_millis(waits.first_ms),
                longest: Duration::from_millis(waits.longest_ms),
                jitter: waits.jitter,
            })
    }

    fn limits(settings: &Settings) -> Limits {
        Bounds::set(settings.limits, Limits::bytes, Limits::depth)
    }

    fn domains(settings: &Settings) -> Option<Vec<HostName>> {
        settings.domains.as_ref().map(|names| {
            names
                .iter()
                .map(|name| HostName::new(name).unwrap())
                .collect()
        })
    }

    fn frame(text: &SecretText) -> Json {
        serde_json::from_str(&text.expose()).unwrap()
    }

    pub(crate) fn stopped(error: &Error) -> Json {
        let mut stop = json!({ "kind": error.kind() });
        if let Some(code) = error.code() {
            stop["code"] = json!(code);
        }
        if let Some(status) = error.status() {
            stop["status"] = json!(status);
        }
        if let Some(said) = error.said() {
            stop["said"] = json!(said.as_str());
        }
        json!({ "stop": stop })
    }

    fn answered<E>(
        effects: Result<Vec<E>, Error>,
        deadline: Option<Timestamp>,
        shown: impl Fn(&E) -> Json,
    ) -> Json {
        match effects {
            Ok(effects) => json!({
                "out": effects.iter().map(shown).collect::<Vec<Json>>(),
                "deadline_ms": since(deadline),
            }),
            Err(error) => json!({ "error": error.kind(), "deadline_ms": since(deadline) }),
        }
    }

    /// A connection lost for `cause`, and the `wait` before the next.
    pub(crate) fn lost(cause: &Lost, wait: Duration) -> Json {
        let mut shown = json!({
            "cause": cause.kind(),
            "wait_ms": u64::try_from(wait.as_millis()).unwrap(),
        });
        match cause {
            Lost::Closed(code) => shown["code"] = json!(code),
            Lost::Unaddressed { status, said } => {
                shown["status"] = json!(status);
                shown["said"] = json!(said.as_ref().map(Quoted::as_str));
            }
            other => {
                let request = other.unanswered().map(HttpError::kind);
                let socket = other.connection().map(SocketError::kind);
                if let Some(kind) = request.or(socket) {
                    shown["unanswered"] = json!(kind);
                }
            }
        }
        shown
    }

    fn discord_effect(effect: &discord::Effect) -> Json {
        match effect {
            discord::Effect::Connect(url) => json!({ "connect": url }),
            discord::Effect::Send(text) => json!({ "send": frame(text) }),
            discord::Effect::Close(code) => json!({ "close": code }),
            discord::Effect::Dispatch(dispatch) => json!({ "dispatch": {
                "name": dispatch.name(),
                "sequence": dispatch.sequence(),
                "data": serde_json::from_str::<Json>(dispatch.data()).unwrap(),
            }}),
            discord::Effect::Lost { cause, wait } => json!({ "lost": lost(cause, *wait) }),
            discord::Effect::Stop(error) => stopped(error),
            other => panic!("an effect the runner does not know: {other:?}"),
        }
    }

    fn slack_effect(effect: &slack::Effect) -> Json {
        match effect {
            slack::Effect::Open(request) => json!({ "open": {
                "method": request.method.as_str(),
                "url": request.url.expose().as_str(),
                "headers": request
                    .headers
                    .iter()
                    .map(|(name, value)| json!([name, value.expose().as_str()]))
                    .collect::<Vec<Json>>(),
            }}),
            slack::Effect::Connect { link, address } => json!({ "connect": {
                "link": link.get(),
                "url": address.expose().as_str(),
            }}),
            slack::Effect::Send { link, frame: text } => json!({ "send": {
                "link": link.get(),
                "frame": frame(text),
            }}),
            slack::Effect::Close { link, code } => json!({ "close": {
                "link": link.get(),
                "code": code,
            }}),
            slack::Effect::Hello { connections } => {
                json!({ "hello": { "connections": connections } })
            }
            slack::Effect::Envelope(envelope) => json!({ "envelope": {
                "id": envelope.id(),
                "kind": envelope.kind(),
                "payload": serde_json::from_str::<Json>(envelope.payload()).unwrap(),
                "accepts_response_payload": envelope.accepts_response_payload(),
                "retry_attempt": envelope.retry_attempt(),
                "retry_reason": envelope.retry_reason(),
            }}),
            slack::Effect::Lost { link, cause, wait } => {
                let mut shown = lost(cause, *wait);
                shown["link"] = json!(link.map(slack::Link::get));
                json!({ "lost": shown })
            }
            slack::Effect::Stop(error) => stopped(error),
            other => panic!("an effect the runner does not know: {other:?}"),
        }
    }

    /// The Discord session `settings` and `draws` make.
    pub(crate) fn discord_made(settings: &Settings, draws: &[u16]) -> discord::Session<FakeRandom> {
        let mut chosen = discord::Settings::new()
            .backoff(backoff(settings))
            .limits(limits(settings));
        if let Some(hello) = settings.hello_ms {
            chosen = chosen.hello_within(Duration::from_millis(hello));
        }
        if let Some(domains) = domains(settings) {
            chosen = chosen.domains(domains);
        }
        if let Some(gateway) = &settings.gateway {
            chosen = chosen.gateway(gateway).unwrap();
        }
        if settings.caller_waits == Some(true) {
            chosen = chosen.caller_waits();
        }
        let test = "test".to_owned();
        let mut identify = discord::Identify::new(settings.intents.unwrap_or(0)).properties(
            settings.os.as_ref().unwrap_or(&test),
            settings.browser.as_ref().unwrap_or(&test),
            settings.device.as_ref().unwrap_or(&test),
        );
        if let Some([id, count]) = settings.shard {
            identify = identify.shard(id, count).unwrap();
        }
        let token = settings.token.as_deref().unwrap_or("discord-bot-token");
        match &settings.resume_from {
            Some(left) => discord::Session::resume_from(
                Secret::new(token),
                identify,
                chosen,
                random(draws),
                discord::Resumable::new(
                    Secret::new(left.session_id.as_str()),
                    left.sequence,
                    left.url.as_deref(),
                )
                .unwrap(),
            ),
            None => discord::Session::new(Secret::new(token), identify, chosen, random(draws)),
        }
    }

    fn discord_session(input: &Input) -> Vec<Json> {
        let mut session = discord_made(&input.settings, &input.draws);
        input
            .steps
            .iter()
            .map(|step| {
                let now = at(step.at_ms);
                if step.resumable == Some(true) {
                    let resumable = session.resumable().map(|resumable| {
                        json!({
                            "session_id": resumable.session_id().expose().as_str(),
                            "sequence": resumable.sequence(),
                            "url": resumable.url(),
                        })
                    });
                    return json!({
                        "resumable": resumable,
                        "deadline_ms": since(session.deadline()),
                    });
                }
                if step.standing == Some(true) {
                    let beat = session
                        .beat_every()
                        .map(|every| u64::try_from(every.as_millis()).unwrap());
                    return json!({
                        "standing": { "beat_ms": beat, "taken_up": session.taken_up() },
                        "deadline_ms": since(session.deadline()),
                    });
                }
                let effects = if step.start == Some(true) {
                    Ok(session.start(now))
                } else if step.tick == Some(true) {
                    Ok(session.tick(now))
                } else if step.stop == Some(true) {
                    Ok(session.stop())
                } else if step.suspend == Some(true) {
                    Ok(session.suspend())
                } else if let Some(frame) = &step.frame {
                    session.received(now, frame)
                } else if let Some(code) = &step.closed {
                    let code = code.as_u64().map(|code| u16::try_from(code).unwrap());
                    Ok(session.closed(now, code))
                } else if let Some(sent) = &step.send {
                    session.send(now, sent.op, &sent.d.to_string())
                } else {
                    panic!("a Discord step the runner does not know");
                };
                answered(effects, session.deadline(), discord_effect)
            })
            .collect()
    }

    pub(crate) fn slack_answer(answer: &Answer) -> Result<Response, HttpError> {
        match &answer.unanswered {
            Some(kind) => {
                let kind = UnansweredKind::named(kind).unwrap_or_else(|| {
                    panic!("an unanswered kind the runner does not know: {kind}")
                });
                Err(HttpError::new(
                    kind,
                    &SecretText::plain(lunarlight_slack::API),
                    "scripted",
                ))
            }
            None => Ok(Response::new(
                answer.status.unwrap(),
                Headers::received(answer.headers.clone()),
                answer.body.clone(),
            )),
        }
    }

    /// The Slack session `settings` and `draws` make, or why it is not
    /// made.
    pub(crate) fn slack_made(
        settings: &Settings,
        draws: &[u16],
    ) -> Result<slack::Session<FakeRandom>, Error> {
        let mut chosen = slack::Settings::new()
            .backoff(backoff(settings))
            .limits(limits(settings));
        if let Some(hello) = settings.hello_ms {
            chosen = chosen.hello_within(Duration::from_millis(hello));
        }
        if let Some(domains) = domains(settings) {
            chosen = chosen.domains(domains);
        }
        if let Some(renew) = settings.renew_before_ms {
            chosen = chosen.renew_before(Duration::from_millis(renew));
        }
        if let Some(lasts) = settings.lasts_at_most_ms {
            chosen = chosen.lasts_at_most(Duration::from_millis(lasts));
        }
        if let Some(api) = &settings.api {
            chosen = chosen.api(api);
        }
        if let Some(agent) = &settings.agent {
            chosen = chosen.agent(agent)?;
        }
        let token = settings.token.as_deref().unwrap_or("slack-app-token");
        slack::Session::new(Secret::new(token), chosen, random(draws))
    }

    fn slack_session(input: &Input) -> Result<Vec<Json>, Error> {
        let mut session = slack_made(&input.settings, &input.draws)?;
        let mut newest = slack::Link::new(0);
        Ok(input
            .steps
            .iter()
            .map(|step| {
                let now = at(step.at_ms);
                let link = step.link.map_or(newest, slack::Link::new);
                let effects = if step.start == Some(true) {
                    Ok(session.start())
                } else if step.tick == Some(true) {
                    Ok(session.tick(now))
                } else if step.stop == Some(true) {
                    Ok(session.stop())
                } else if let Some(frame) = &step.frame {
                    session.received(now, link, frame)
                } else if let Some(closed) = &step.closed {
                    let code = closed.as_u64().map(|code| u16::try_from(code).unwrap());
                    Ok(session.closed(now, link, code))
                } else if let Some(answer) = &step.answer {
                    Ok(session.answered(now, &slack_answer(answer)))
                } else if let Some(acknowledged) = &step.acknowledge {
                    let payload = acknowledged.payload.as_ref().map(Json::to_string);
                    session.acknowledge(&acknowledged.envelope_id, payload.as_deref())
                } else {
                    panic!("a Slack step the runner does not know");
                };
                if let Ok(effects) = &effects {
                    for effect in effects {
                        if let slack::Effect::Connect { link, .. } = effect {
                            newest = *link;
                        }
                    }
                }
                answered(effects, session.deadline(), slack_effect)
            })
            .collect())
    }

    fn answer_case(case: &str, input: Json) -> Json {
        let mut kinds = case.split('/');
        let session = |input| serde_json::from_value::<Input>(input).unwrap();
        let steps = match (kinds.next(), kinds.next()) {
            (Some("driven"), Some(platform)) => return crate::driven::answer(platform, input),
            (Some("discord"), _) => discord_session(&session(input)),
            (Some("slack"), _) => match slack_session(&session(input)) {
                Ok(steps) => steps,
                Err(error) => return json!({ "error": error.kind() }),
            },
            _ => panic!("a case the runner does not know: {case}"),
        };
        json!({ "ok": steps })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/gateway"),
            "gateway",
            |vector: Vector<Json>| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}

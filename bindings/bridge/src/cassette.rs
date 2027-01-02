//! A cassette of recorded HTTP exchanges: read, scrubbed, replayed, and
//! recorded through the host's own client, which the bridge asks as a
//! question.
//!
//! A cassette is read from the text of its file, within limits written as
//! JSON, `{ "bytes": 1048576 }`, or `{}` for the reader's defaults. What it
//! holds is written as JSON as [`Cassette::exchanges`] says, and the file
//! again as [`Cassette::written`] writes it.
//!
//! A request crosses as JSON:
//!
//! ```text
//! { "method": "POST",
//!   "url": [{ "plain": "https://api.example/v1/notes?key=" }, { "secret": 0 }],
//!   "headers": [["authorization", [{ "plain": "Bearer " }, { "secret": 1 }]],
//!               ["content-type", "application/json"]],
//!   "body": { "text": "{\"title\":\"a\"}" },
//!   "sealed": false }
//! ```
//!
//! The URL and each header's value are texts, plain or in pieces, where a
//! credential is the secret handle at its place among those the call is
//! handed. The body is written as a cassette writes one, `{ "text": "…" }`
//! or `{ "base64": "…" }`, or left out where there is none, and `sealed`
//! is whether it carries a secret, so that it is not recorded. A response
//! answers `{ "status", "headers", "body" }`, its headers `[name, value]`
//! pairs as they were answered, as [`Cassette::exchanges`] writes them, and
//! its body `{ "text": "…" }`, `{ "base64": "…" }` where it is not UTF-8,
//! or `null` where it was not kept: a replay answers what the cassette
//! holds, and a recorder what the host's own client answered. A request
//! that went unanswered is a [`Failure`] of the way it went unanswered:
//! `unsendable`, `refused`, `unconnected`, `broken` or `timed_out`.
//!
//! A scrub is written as JSON, each part of it left out for what ships:
//!
//! ```text
//! { "rules": { "shapes": [{ "standard": 0 }, { "name": "acme", "pattern": "acme_[a-z]{8}" }] },
//!   "knowing": [0], "replacing": [[1, "acct-1"]],
//!   "renumbering": { "digits": [6, 8], "first": 100000 },
//!   "keeping": ["x-request-id"], "showing": ["x-hub-signature"], "at_most": 65536 }
//! ```
//!
//! `rules` are the redactor's, as `redact` writes them, without values it
//! knows: a secret the scrub is told of is a handle, and `knowing` names
//! each by its place. `replacing` writes the text after each secret named
//! by its place wherever it is: an account or a name that is not to be
//! written, held as a secret for that reason. `renumbering` renumbers ids
//! of as many digits from `first`, `keeping` keeps response headers beside
//! those that ship, `showing` keeps the value of a header whose name says it
//! carries a credential, and `at_most` is the longest body kept, in bytes.
//!
//! A cassette's credentials never cross as text: every secret a request
//! carries is a handle, and what a recorder hands over is scrubbed and
//! refused, as `leak`, while a secret it sent or was told of is still in
//! it, in any of redact's spellings.

use std::fmt;
use std::str::from_utf8;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_cassette::{Body, Ids, Limits, Matching, Scrub, ScrubError};
use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_http::{
    Headers, Http, HttpError, Method, PathTemplate, Request, Response, UnansweredKind,
    UnconnectedKind,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, at_once, read, written};
use crate::given::never_null;
use crate::instant::Instant;
use crate::object::{Object, read_object};
use crate::redact::{Read, Rules, built};
use crate::secret::{Secret, Written, handed, text};
use crate::task::{Desk, Step, suspended};

/// The methods a request is sent with, as HTTP spells them.
const METHODS: [Method; 6] = [
    Method::Get,
    Method::Head,
    Method::Post,
    Method::Put,
    Method::Patch,
    Method::Delete,
];

/// Recorded HTTP exchanges, read from a file or handed over by a recorder.
///
/// Its `Debug` shows a URL without its credentials, a header by its name
/// and a body by its length.
#[derive(Debug, Clone)]
pub struct Cassette(lunarlight_cassette::Cassette);

/// The limits a cassette is read within.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Within {
    #[serde(default, deserialize_with = "never_null")]
    bytes: Option<usize>,
}

impl Cassette {
    /// The cassette the text of a file, `text`, holds, read within
    /// `limits`, `{ "bytes": <n> }` as JSON, or `{}` for the defaults.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the reader's kind, `not_json`, `too_long`, `version`
    /// or `invalid`, with the name it most likely meant in its detail,
    /// `meant`, where a name of the format is misspelt; and of kind
    /// `request` where `limits` is not JSON of its shape.
    pub fn read(text: &str, limits: &str) -> Result<Self, Failure> {
        let within: Within = read_object(limits)?;
        let limits = within
            .bytes
            .map_or_else(Limits::new, |bytes| Limits::new().bytes(bytes));
        lunarlight_cassette::Cassette::from_json(text, limits)
            .map(Self)
            .map_err(|error| unread(&error))
    }

    /// What it holds, as JSON:
    ///
    /// ```text
    /// { "recorded_at": "2026-12-14T09:00:00Z",
    ///   "exchanges": [{ "request": { "method", "url", "headers", "body" },
    ///                   "response": { "status", "headers", "body" },
    ///                   "latency_ms": 12 }] }
    /// ```
    ///
    /// An exchange that went unanswered has `"failure": "<kind>"` in place
    /// of its `response`, and beside an `unconnected` one
    /// `"unconnected": "timed_out" | "untrusted"`, why no connection was
    /// made, where the file says. A body is `{ "text": "…", "scrubbed": false }`,
    /// `{ "base64": "…", "scrubbed": false }` where it is not UTF-8, or
    /// `{ "omitted": "too_long" | "secret" }`, and what the file does not
    /// hold is `null`. It is the file's to say: one written elsewhere may
    /// hold what a recorder here would have scrubbed.
    #[must_use]
    pub fn exchanges(&self) -> String {
        let exchanges = self.0.exchanges.iter().map(|exchange| {
            let request = &exchange.request;
            let (kind, answer) = match &exchange.answer {
                Ok(response) => (
                    "response",
                    json!({
                        "status": response.status,
                        "headers": response.headers,
                        "body": held(&response.body),
                    }),
                ),
                Err(failure) => ("failure", failure.name().into()),
            };
            let written = json!({
                "request": {
                    "method": request.method,
                    "url": request.url,
                    "headers": request.headers,
                    "body": held(&request.body),
                },
                kind: answer,
                "latency_ms": exchange.latency_ms,
            });
            match (written, exchange.unconnected) {
                (Value::Object(mut written), Some(why)) => {
                    written.insert("unconnected".to_owned(), why.name().into());
                    Value::Object(written)
                }
                (written, _) => written,
            }
        });
        written(&json!({
            "recorded_at": self.0.recorded_at.map(|at| at.to_string()),
            "exchanges": exchanges.collect::<Vec<_>>(),
        }))
    }

    /// The text of its file, as every implementation writes it.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the reader's kind where it holds what no file can:
    /// a request no client sends.
    pub fn written(&self) -> Result<String, Failure> {
        self.0.to_json().map_err(|error| unread(&error))
    }

    /// The cassette, scrubbed by `scrub`, written as JSON as above, each
    /// secret it names the one at its place in `secrets`: for one that was
    /// recorded elsewhere, or before these rules.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `leak` where a credential is still in it, with
    /// the places it is at in its detail, `places`, and of kind `rules` or
    /// `format` where the rules make no redactor or it cannot be written;
    /// of kind `pattern` for a shape that cannot be made; and of kind
    /// `request` where `scrub` is not JSON of its shape, names a secret it
    /// was not handed or one whose value is not UTF-8.
    pub fn scrubbed(&self, scrub: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let scrub = scrubbing(read_object(scrub)?, secrets)?;
        scrub
            .scrubbed(&self.0)
            .map(Self)
            .map_err(|why| refused(&why))
    }
}

/// A body as JSON writes one: its text, or its bytes in base64, with
/// whether scrubbing changed it, or why it is not in the cassette.
fn held(body: &Body) -> Value {
    match body {
        Body::Omitted(why) => json!({ "omitted": why.name() }),
        Body::Held { bytes, scrubbed } => {
            let (form, held) = from_utf8(bytes).map_or_else(
                |_| ("base64", encode_base64(bytes)),
                |text| ("text", text.to_owned()),
            );
            json!({ form: held, "scrubbed": scrubbed })
        }
    }
}

/// A scrub, as a host writes one.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Scrubbing {
    #[serde(default, deserialize_with = "never_null")]
    rules: Option<Object<Rules>>,
    #[serde(default)]
    knowing: Vec<usize>,
    #[serde(default)]
    replacing: Vec<(usize, String)>,
    #[serde(default, deserialize_with = "never_null")]
    renumbering: Option<Renumbering>,
    #[serde(default)]
    keeping: Vec<String>,
    #[serde(default)]
    showing: Vec<String>,
    #[serde(default, deserialize_with = "never_null")]
    at_most: Option<usize>,
}

/// The ids a recording renumbers: of as many digits, from `first`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Renumbering {
    digits: (usize, usize),
    first: u64,
}

/// The scrub `given` writes, each secret it names taken from `secrets`.
///
/// # Errors
///
/// As [`Cassette::scrubbed`], but for the refusals of the scrub itself.
fn scrubbing(given: Scrubbing, secrets: &[&Secret]) -> Result<Scrub, Failure> {
    let handed = |place: usize| handed(secrets, place)?.text();
    let mut scrub = Scrub::default();
    if let Some(Object(rules)) = given.rules {
        if rules.knows() {
            return Err(Failure::new(
                Failure::REQUEST,
                "a scrub's rules know and hand no values: each secret is a handle `knowing` names",
            ));
        }
        scrub = scrub.redacting(built(rules, &[])?);
    }
    let known = given.knowing.into_iter().map(handed);
    scrub = scrub.knowing(known.collect::<Result<Vec<_>, _>>()?);
    for (place, to) in given.replacing {
        scrub = scrub.replacing(handed(place)?.expose(), &to);
    }
    if let Some(Renumbering {
        digits: (fewest, most),
        first,
    }) = given.renumbering
    {
        scrub = scrub.renumbering(Ids::new(fewest..=most, first));
    }
    for name in given.keeping {
        scrub = scrub.keeping(&name);
    }
    for name in given.showing {
        scrub = scrub.showing(&name);
    }
    if let Some(bytes) = given.at_most {
        scrub = scrub.at_most(bytes);
    }
    Ok(scrub)
}

/// Why a cassette could not be read or written, as the host is told it.
fn unread(error: &lunarlight_cassette::ReadError) -> Failure {
    let failure = Failure::new(error.kind(), error).said_by(error);
    match error.meant() {
        Some(meant) => failure.with("meant", meant),
        None => failure,
    }
}

/// Why a recording is not handed over, as the host is told it: the places
/// a credential is still at, and never the credential.
fn refused(why: &ScrubError) -> Failure {
    let failure = Failure::new(why.kind(), why).said_by(why);
    match why {
        ScrubError::Leak(leaks) => {
            let places = leaks.places().iter().map(ToString::to_string);
            failure.with("places", places.collect::<Vec<_>>())
        }
        _ => failure,
    }
}

/// A request, as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sent {
    method: String,
    url: Written,
    #[serde(default)]
    headers: Vec<(String, Written)>,
    body: Option<Form>,
    #[serde(default)]
    sealed: bool,
}

/// The request `sent` writes, each secret it names taken from `secrets`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `sent` is not JSON of its shape,
/// its method is none HTTP's client sends, its body is no base64 where it
/// says it is, or a text names a secret it was not handed or one whose
/// value is not UTF-8.
fn request(sent: &str, secrets: &[&Secret]) -> Result<Request, Failure> {
    let sent: Sent = read(sent)?;
    let method = METHODS
        .into_iter()
        .find(|method| method.as_str() == sent.method)
        .ok_or_else(|| {
            Failure::new(
                Failure::REQUEST,
                "the method is none of GET, HEAD, POST, PUT, PATCH and DELETE",
            )
        })?;
    let body = sent.body.map(Form::bytes).transpose();
    let body = body.map_err(|()| Failure::new(Failure::REQUEST, "the body is no base64"))?;
    let url = text(sent.url, secrets)?;
    let mut request = Request::new(method, url).body(body.unwrap_or_default());
    for (name, value) in sent.headers {
        request = request.header(name, text(value, secrets)?);
    }
    request.sealed = sent.sealed;
    Ok(request)
}

/// `response` as the host is answered it: each header as it was answered,
/// for a replay as the cassette holds it and for a recorder as the host's
/// client gave it, which is what the code under test reads. What a
/// recording hands over is scrubbed apart from this.
fn answered(response: &Response) -> String {
    let headers: Vec<(&str, String)> = response
        .headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.expose().as_str().to_owned()))
        .collect();
    let body = response.body.as_deref().map(|bytes| {
        from_utf8(bytes).map_or_else(
            |_| json!({ "base64": encode_base64(bytes) }),
            |text| json!({ "text": text }),
        )
    });
    written(&json!({ "status": response.status, "headers": headers, "body": body }))
}

/// How a request went unanswered, as the host is told it: its URL without
/// a credential, and why, with why no connection was made in its detail,
/// `unconnected`, where the cassette says.
fn unanswered(error: &HttpError) -> Failure {
    let failure = Failure::new(error.unanswered().name(), error).said_by(error);
    match error.unconnected() {
        Some(why) if why != UnconnectedKind::Other => failure.with("unconnected", why.name()),
        _ => failure,
    }
}

/// A replay's rules, as a host writes them.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Replaying {
    #[serde(default)]
    matching: Object<Same>,
    #[serde(default)]
    repeating: bool,
    #[serde(default)]
    in_order: bool,
    #[serde(default)]
    strays_answered: bool,
}

/// When a request is the one that was recorded.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Same {
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default, deserialize_with = "never_null")]
    query: Option<Vec<String>>,
    #[serde(default)]
    headers: Vec<String>,
}

/// A cassette played back: each request is answered with what was recorded
/// for the request it matches.
pub struct Replay(lunarlight_cassette::Replay);

/// What it plays, and nothing of what it was asked.
impl fmt::Debug for Replay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Replay").finish_non_exhaustive()
    }
}

impl Replay {
    /// A replay of `cassette` by `rules`, as JSON:
    ///
    /// ```text
    /// { "matching": { "paths": ["/notes/{id}"], "query": ["page"], "headers": ["authorization"] },
    ///   "repeating": false, "in_order": false, "strays_answered": false }
    /// ```
    ///
    /// Without rules, `{}`, a request is the same where its method, its URL
    /// and its body are, each exchange answers once and has to be asked for.
    /// `paths` are templates two paths are the same for, `query` the keys
    /// the query is compared by, left out for all of it, and `headers` the
    /// headers that are compared; `repeating` lets the last exchange that
    /// matches answer again, `in_order` holds to the order they were
    /// recorded in, and `strays_answered` lets a request the cassette holds
    /// no answer to pass at [`finish`](Self::finish).
    ///
    /// # Errors
    ///
    /// A [`Failure`] of a path template's own kind where one cannot be
    /// read, with the template's place in its detail, `place`, and of kind
    /// `request` where `rules` is not JSON of its shape.
    pub fn new(cassette: &Cassette, rules: &str) -> Result<Self, Failure> {
        let rules: Replaying = read_object(rules)?;
        let Object(same) = &rules.matching;
        let mut matching = Matching::default();
        for (place, template) in same.paths.iter().enumerate() {
            let template = PathTemplate::new(template)
                .map_err(|why| Failure::new(why.kind(), why).with("place", place))?;
            matching = matching.path(template);
        }
        if let Some(keys) = &same.query {
            let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
            matching = matching.query(&keys);
        }
        for name in &same.headers {
            matching = matching.header(name);
        }
        let mut replay = lunarlight_cassette::Replay::new(cassette.0.clone()).matching(matching);
        if rules.repeating {
            replay = replay.repeating();
        }
        if rules.in_order {
            replay = replay.in_order();
        }
        if rules.strays_answered {
            replay = replay.strays_answered();
        }
        Ok(Self(replay))
    }

    /// The answer to the request `request` writes, each secret it names the
    /// one at its place in `secrets`: `{ "status", "headers", "body" }`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the way the request goes unanswered: `refused`
    /// where the cassette holds no answer to it, or the way it was recorded
    /// as unanswered; and of kind `request` where `request` is not JSON of
    /// its shape.
    pub fn send(&self, request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
        let request = self::request(request, secrets)?;
        at_once(self.0.send(request), |error| unanswered(&error))
            .map(|response| answered(&response))
    }

    /// Whether each request was one the cassette holds, and each exchange
    /// that had to be asked for was.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `strayed`, with each request that was not, in
    /// a line without its credentials (`unmatched`), and each exchange that
    /// was not asked for, by its place and its request (`unused`, each
    /// `{ "place", "request" }`), in its detail.
    pub fn finish(&self) -> Result<(), Failure> {
        self.0.finish().map_err(|strayed| {
            let unused: Vec<Value> = strayed
                .unused()
                .iter()
                .map(|(place, request)| json!({ "place": place, "request": request }))
                .collect();
            Failure::new(strayed.kind(), &strayed)
                .said_by(&strayed)
                .with("unmatched", strayed.unmatched())
                .with("unused", unused)
        })
    }
}

/// What a recorder records, as a host writes it.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Recording {
    #[serde(default)]
    scrub: Object<Scrubbing>,
    #[serde(default)]
    timing: bool,
    #[serde(default)]
    naming: bool,
}

/// The host's clock, as a recorder reads it.
type Now = Box<dyn Fn() -> Option<Instant> + Send + Sync>;

/// The engine's recorder, sending through the host's client.
type Engine = lunarlight_cassette::Recorder<Sender, Read<Now>>;

/// A recorder: each request is sent by the host's own client, asked as a
/// question, and recorded with its answer.
///
/// The host is asked `{ "port": "http", "call": "send" }`, to send the
/// request the call was handed, as its client sends it, and answers
/// `{ "ok": { "status", "headers", "body" } }`, the body `{ "text": "…" }`,
/// `{ "base64": "…" }` or `null` where it was longer than its client
/// keeps, or `{ "error": "<kind>" }` with the way it went unanswered. The
/// request is not in the question: the host holds it, its secrets as the
/// handles it handed, so none crosses back.
pub struct Recorder {
    recording: Arc<Engine>,
    host: Arc<Host>,
}

/// What it wraps, and nothing of what it recorded, which is not scrubbed
/// yet.
impl fmt::Debug for Recorder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recorder").finish_non_exhaustive()
    }
}

/// Where the host's client is asked: the desk of the call that sends.
///
/// The engine's recorder holds the client it sends through for as long as
/// it records, and each call asks on a desk of its own, so the call leaves
/// its desk here for the client to take as the request is handed to it.
/// That is in the call's first step, which one call takes at a time.
#[derive(Default)]
struct Host {
    first: Mutex<()>,
    desk: Mutex<Option<Arc<Desk>>>,
}

impl Host {
    /// The desk the call that sends left, taken so no other call asks on
    /// it.
    fn taken(&self) -> Option<Arc<Desk>> {
        // Nothing that holds the lock can panic, so a poisoned lock holds
        // what it held.
        self.desk
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

/// The host's client, asked through the question loop.
struct Sender(Arc<Host>);

impl Http for Sender {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let desk = self.0.taken();
        async move {
            let (most, url) = (request.reads(), request.url);
            let Some(desk) = desk else {
                return Err(HttpError::new(
                    UnansweredKind::Unconnected,
                    &url,
                    "no call was there to ask the host's client",
                ));
            };
            let question = json!({ "port": "http", "call": "send" });
            let expected = "a response, { status, headers, body }, its body text, base64 or null";
            match desk.call::<Received>(&question, expected).await {
                Ok(received) => Ok(received.response().within(most)),
                Err(declined) => Err(declined.either(
                    || {
                        HttpError::new(
                            UnansweredKind::Broken,
                            &url,
                            "the host's answer cannot be read",
                        )
                    },
                    |kind| {
                        let why = UnansweredKind::ALL
                            .into_iter()
                            .find(|why| why.name() == kind);
                        let why = why.unwrap_or_else(|| {
                            desk.unreadable("the way a request went unanswered");
                            UnansweredKind::Broken
                        });
                        HttpError::new(why, &url, "the host's client answered so")
                    },
                )),
            }
        }
    }
}

/// A response, as the host's client answers it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Received {
    status: u16,
    #[serde(default)]
    headers: Vec<(String, String)>,
    body: Option<Decoded>,
}

/// A body, as text or in base64.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum Form {
    Text(String),
    Base64(String),
}

impl Form {
    /// The bytes it writes, or nothing where it is no base64.
    fn bytes(self) -> Result<Vec<u8>, ()> {
        match self {
            Self::Text(text) => Ok(text.into_bytes()),
            Self::Base64(encoded) => decode_base64(&encoded).ok_or(()),
        }
    }
}

/// A body's bytes, read from its form as it is read: an answer whose body
/// is no base64 cannot be read.
#[derive(Deserialize)]
#[serde(try_from = "Form")]
struct Decoded(Vec<u8>);

impl TryFrom<Form> for Decoded {
    type Error = &'static str;

    fn try_from(form: Form) -> Result<Self, Self::Error> {
        form.bytes().map(Self).map_err(|()| "the body is no base64")
    }
}

impl Received {
    /// The response it answers, held to no limit until the request it
    /// answers reads it within its own.
    fn response(self) -> Response {
        Response {
            status: self.status,
            headers: Headers::received(self.headers),
            body: self.body.map(|Decoded(bytes)| bytes),
            most: usize::MAX,
        }
    }
}

impl Recorder {
    /// A recorder of `recording`, as JSON:
    ///
    /// ```text
    /// { "scrub": { … }, "timing": false, "naming": false }
    /// ```
    ///
    /// `scrub` is a scrub as above, each secret it names the one at its
    /// place in `secrets`; `timing` keeps how long each answer took, which
    /// is another time in every recording; and `naming` writes the name of
    /// each secret in a URL or a header, `[REDACTED:API_TOKEN]`, so a
    /// replay tells one token from another. `now` reads the host's clock,
    /// or none where it cannot be read.
    ///
    /// # Errors
    ///
    /// As [`Cassette::scrubbed`] for the scrub, and a [`Failure`] of kind
    /// `request` where `recording` is not JSON of its shape.
    pub fn new(
        recording: &str,
        secrets: &[&Secret],
        now: impl Fn() -> Option<Instant> + Send + Sync + 'static,
    ) -> Result<Self, Failure> {
        let given: Recording = read_object(recording)?;
        let host = Arc::new(Host::default());
        let clock: Now = Box::new(now);
        let scrub = scrubbing(given.scrub.0, secrets)?;
        let mut recorder = Engine::new(Sender(Arc::clone(&host)), Read(clock)).scrubbing(scrub);
        if given.timing {
            recorder = recorder.timing();
        }
        if given.naming {
            recorder = recorder.naming();
        }
        Ok(Self {
            recording: Arc::new(recorder),
            host,
        })
    }

    /// Sends the request `request` writes, each secret it names the one at
    /// its place in `secrets`, through the host's client, and records it:
    /// it asks the host to send it, and is done with the response,
    /// `{ "status", "headers", "body" }`.
    ///
    /// It is done with a [`Failure`] of the way the request went
    /// unanswered, where the host answers one or the request is one no
    /// client sends, and of kind `request` where `request` is not JSON of
    /// its shape or the host's answer cannot be read.
    #[must_use]
    pub fn send(&self, request: &str, secrets: &[&Secret]) -> Step<String> {
        let request = match self::request(request, secrets) {
            Ok(request) => request,
            Err(failure) => return Step::Done(Err(failure)),
        };
        // Nothing that holds the lock can panic, so a poisoned lock holds
        // what it held.
        let _first = self
            .host
            .first
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let desk = Arc::new(Desk::default());
        *self
            .host
            .desk
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&desk));
        let recording = Arc::clone(&self.recording);
        let step = suspended(desk, async move {
            let answer = recording.send(request).await;
            answer
                .map(|response| answered(&response))
                .map_err(|error| unanswered(&error))
        });
        // A request refused before it was handed to the client left its
        // desk behind.
        drop(self.host.taken());
        step
    }

    /// What was recorded, scrubbed: what a test writes to its file with
    /// [`Cassette::written`].
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `leak` where a credential is still in it, with
    /// the places it is at in its detail, `places`, and of kind `rules` or
    /// `format` where the rules make no redactor or it cannot be written.
    pub fn cassette(&self) -> Result<Cassette, Failure> {
        self.recording
            .cassette()
            .map(Cassette)
            .map_err(|why| refused(&why))
    }
}

#[cfg(test)]
mod tests;

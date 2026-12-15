//! Traces, metrics and logs as OpenTelemetry carries them: a span's context
//! read from a request and carried on, and a tracer, a meter and a logger
//! that keep what they are told, each text through a redactor, until the
//! host sends it to its collector.
//!
//! # Contexts
//!
//! [`traceparent`] and [`tracestate`] read each header on its own, and
//! [`received`] a request's headers, `[[name, value], …]`, as W3C Trace
//! Context has them. A context crosses as JSON:
//!
//! ```text
//! { "trace_id": "0af7651916cd43dd8448eb211c80319c", "span_id": "b7ad6b7169203331",
//!   "sampled": true, "remote": true,
//!   "traceparent": "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01",
//!   "tracestate": "congo=t61rcWkgMzE", "members": [["congo", "t61rcWkgMzE"]] }
//! ```
//!
//! and is handed back as it was answered, of which `traceparent`,
//! `tracestate` and `remote` are read: a remote one is another service's,
//! read from a request, and one that is not is a span's begun here.
//! [`carried`] writes the headers a request it sends carries it on in.
//!
//! # A tracer, a meter and a logger
//!
//! Each is made from its configuration, written as JSON, each part of it
//! left out for its default:
//!
//! ```text
//! { "service": "notes",
//!   "resource": [{ "key": "service.version", "text": "1.4.0" }],
//!   "limits": { "records": 2048, "batch": 512, "attributes": 128, "value": 4096,
//!               "wait_ms": 5000, "series": 2000 },
//!   "scope": { "name": "notes-http", "version": "1.0.0" },
//!   "restarting": false }
//! ```
//!
//! `restarting` is a tracer's alone, and a meter's configuration names its
//! `temporality` beside them, `cumulative` or `delta`. An attribute is
//! `{ "key" }` with one of `text`, `int`, `bool` and `double`, a double
//! that is no number of JSON's written `"NaN"`, `"Infinity"` or
//! `"-Infinity"`. Every text passes through the [`Redactor`] each is made
//! with.
//!
//! A host that cannot be called back tells each the time, `now`, in
//! milliseconds since the Unix epoch, as a host's date gives them, wherever
//! it reads its clock; and hands the random bytes a span's ids are drawn
//! from with each span it begins, twenty-four of them, of which a span
//! with a parent draws eight. A span begun with too few is not begun, and
//! counted as `undrawn`.
//!
//! # Exports
//!
//! What a tracer, a logger or a meter takes is an [`Export`]: the request
//! that sends it, which the host's client sends. The collector's address
//! and the headers an [`Endpoint`] is made with are secrets, and cross
//! back as the handles they were handed in as:
//!
//! ```text
//! { "method": "POST", "url": [{ "secret": 0 }],
//!   "headers": [["content-type", "application/x-protobuf"],
//!               ["authorization", [{ "secret": 1 }]]],
//!   "most": 65536 }
//! ```
//!
//! each text plain or in pieces, as a request of `cassette`'s is written,
//! `{ "secret": n }` the handle at `n` among [`Export::secrets`], and
//! the body [`Export::body`]. What the collector answered is handed to the
//! `settle` of what took it as JSON, `{ "status": 200, "headers": [[name,
//! value], …] }` with the body's bytes beside it, or `{ "unanswered":
//! "<kind>" }` with the way it went unanswered: `unsendable`, `refused`,
//! `unconnected`, `broken` or `timed_out`. An answer that is not taken is
//! a [`Failure`] of kind `unanswered`, `refused` or `failed`, which says
//! how many `records` were lost, whether the next request `may_pass`, and
//! the `status` the collector answered with where it answered.
//!
//! Each shows what it holds without a credential: an endpoint and an export
//! the host alone, a tracer, a meter and a logger what came of what they
//! sent, and a span its context.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_http::{Headers, HttpError, Response, UnansweredKind};
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::SecretText;
use lunarlight_trace::{
    Counts, Encoding, ExportError, Kind, Limits, Scope, Severity, Signal, SpanContext, Status,
    Temporality, TraceState, Value, read_traceparent,
};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::failure::{Failure, read, written};
use crate::redact::{Read, Redactor, Told};
use crate::secret::{Secret, Written, text, whole};

/// The most random bytes a span draws: a trace's id and its own.
pub const MOST_DRAWN: usize = 24;

/// A `traceparent`, read: `{ "trace_id", "parent_id", "sampled", "written"
/// }`, the last the `traceparent` a child of the same span carries on.
///
/// # Errors
///
/// A [`Failure`] of its kind, `malformed`, `forbidden_version`,
/// `trailing`, `zero_trace_id` or `zero_parent_id`.
pub fn traceparent(text: &str) -> Result<String, Failure> {
    let read = read_traceparent(text).map_err(|error| Failure::new(error.kind(), error))?;
    Ok(written(&json!({
        "trace_id": read.trace_id().to_string(),
        "parent_id": read.span_id().to_string(),
        "sampled": read.is_sampled(),
        "written": read.traceparent(),
    })))
}

/// The `tracestate` the values of each header of the name, `values`, a
/// JSON list of texts, say together: `{ "members", "written" }`, each
/// member `[key, value]` in order, and the header they are carried on as.
///
/// # Errors
///
/// A [`Failure`] of its kind, `member`, `key`, `value`, `repeated` or
/// `too_many`, or of kind `request` where `values` is no list of texts.
pub fn tracestate(values: &str) -> Result<String, Failure> {
    let values: Vec<String> = read(values)?;
    let state = state(&values)?;
    Ok(written(&json!({
        "members": members(&state),
        "written": state.to_string(),
    })))
}

/// The context a request was sent with, its `headers` `[[name, value], …]`
/// as JSON: as above, or `null` where it carries no trace on.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `headers` is not JSON of that
/// shape.
pub fn received(headers: &str) -> Result<String, Failure> {
    let headers: Vec<(String, String)> = read(headers)?;
    Ok(written(&SpanContext::received(headers).as_ref().map(shown)))
}

/// The headers a request carries `context`, written as above, on in:
/// `[["traceparent", …], ["tracestate", …]]`, the last where its state
/// holds a member.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `context` is not one of the shape
/// above, or of the kind its `traceparent` or `tracestate` is refused for.
pub fn carried(context: &str) -> Result<String, Failure> {
    let context = self::context(read(context)?)?;
    let mut headers = vec![[
        lunarlight_trace::TRACEPARENT.to_owned(),
        context.traceparent(),
    ]];
    if !context.state().is_empty() {
        headers.push([
            lunarlight_trace::TRACESTATE.to_owned(),
            context.state().to_string(),
        ]);
    }
    Ok(written(&headers))
}

/// The state the header's values `values` say.
fn state(values: &[String]) -> Result<TraceState, Failure> {
    TraceState::read(values.iter().map(String::as_str))
        .map_err(|error| Failure::new(error.kind(), error))
}

/// Each member of `state`, `[key, value]`, in order.
fn members(state: &TraceState) -> Vec<[&str; 2]> {
    state.members().map(|(key, value)| [key, value]).collect()
}

/// `context` as a host is answered it.
fn shown(context: &SpanContext) -> Json {
    json!({
        "trace_id": context.trace_id().to_string(),
        "span_id": context.span_id().to_string(),
        "sampled": context.is_sampled(),
        "remote": context.is_remote(),
        "traceparent": context.traceparent(),
        "tracestate": context.state().to_string(),
        "members": members(context.state()),
    })
}

/// A context as a host hands one back: what it was answered, of which
/// these are read.
#[derive(Deserialize)]
struct Handed {
    traceparent: String,
    #[serde(default)]
    tracestate: String,
    #[serde(default = "remote")]
    remote: bool,
}

/// A context a host writes is another service's unless it says it is not.
const fn remote() -> bool {
    true
}

/// The context `handed` stands for.
fn context(handed: Handed) -> Result<SpanContext, Failure> {
    let read =
        read_traceparent(&handed.traceparent).map_err(|error| Failure::new(error.kind(), error))?;
    let state = state(&[handed.tracestate])?;
    let context = if handed.remote {
        read
    } else {
        SpanContext::new(read.trace_id(), read.span_id(), read.is_sampled())
    };
    Ok(context.with_state(state))
}

/// An attribute, as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attribute {
    key: String,
    text: Option<String>,
    int: Option<i64>,
    bool: Option<bool>,
    double: Option<Double>,
}

/// A double, a number of JSON's or the name of one that is none.
#[derive(Deserialize)]
#[serde(untagged)]
enum Double {
    Number(f64),
    Named(String),
}

impl Attribute {
    /// Its key and its value.
    fn told(self) -> Result<(String, Value), Failure> {
        let value = match (self.text, self.int, self.bool, self.double) {
            (Some(text), None, None, None) => Value::Text(text),
            (None, Some(int), None, None) => Value::Int(int),
            (None, None, Some(value), None) => Value::Bool(value),
            (None, None, None, Some(Double::Number(double))) => Value::Double(double),
            (None, None, None, Some(Double::Named(name))) => Value::Double(match name.as_str() {
                "NaN" => f64::NAN,
                "Infinity" => f64::INFINITY,
                "-Infinity" => f64::NEG_INFINITY,
                _ => {
                    return Err(Failure::new(
                        Failure::REQUEST,
                        "a double is a number, NaN, Infinity or -Infinity",
                    ));
                }
            }),
            _ => {
                return Err(Failure::new(
                    Failure::REQUEST,
                    "an attribute gives one of text, int, bool and double",
                ));
            }
        };
        Ok((self.key, value))
    }
}

/// The attributes `json` writes, each a key and its value.
fn attributes(json: &str) -> Result<Vec<(String, Value)>, Failure> {
    let given: Vec<Attribute> = read(json)?;
    given.into_iter().map(Attribute::told).collect()
}

/// What a tracer, a meter and a logger are told before they start.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Described {
    service: String,
    #[serde(default)]
    resource: Vec<Attribute>,
    limits: Option<Limited>,
    scope: Option<Scoped>,
    #[serde(default)]
    restarting: bool,
    temporality: Option<String>,
}

/// The limits, as a host writes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Limited {
    records: Option<usize>,
    batch: Option<usize>,
    attributes: Option<usize>,
    value: Option<usize>,
    wait_ms: Option<u64>,
    series: Option<usize>,
}

impl Limited {
    /// The limits it writes, each it leaves out the default.
    fn limits(&self) -> Limits {
        let mut limits = Limits::new();
        if let Some(records) = self.records {
            limits = limits.records(records);
        }
        if let Some(batch) = self.batch {
            limits = limits.batch(batch);
        }
        if let Some(attributes) = self.attributes {
            limits = limits.attributes(attributes);
        }
        if let Some(value) = self.value {
            limits = limits.value(value);
        }
        if let Some(wait) = self.wait_ms {
            limits = limits.wait(std::time::Duration::from_millis(wait));
        }
        if let Some(series) = self.series {
            limits = limits.series(series);
        }
        limits
    }
}

/// The scope, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scoped {
    name: String,
    version: Option<String>,
}

impl Described {
    /// The configuration `json` writes, of which a tracer alone reads
    /// `restarting` and a meter alone `temporality`.
    fn read(json: &str, of: &str) -> Result<Self, Failure> {
        let described: Self = read(json)?;
        let (restarting, temporality) = (of == "tracer", of == "meter");
        if (described.restarting && !restarting) || (described.temporality.is_some() != temporality)
        {
            return Err(Failure::new(
                Failure::REQUEST,
                format_args!(
                    "a {of} reads what is its own alone: restarting is a tracer's, and a meter names its temporality"
                ),
            ));
        }
        Ok(described)
    }

    /// Its resource, each attribute a key and its value.
    fn resource(&mut self) -> Result<Vec<(String, Value)>, Failure> {
        std::mem::take(&mut self.resource)
            .into_iter()
            .map(Attribute::told)
            .collect()
    }

    /// Its limits.
    fn limits(&self) -> Limits {
        self.limits
            .as_ref()
            .map_or_else(Limits::new, Limited::limits)
    }

    /// Its scope.
    fn scope(&self) -> Scope {
        self.scope.as_ref().map_or_else(Scope::default, |scoped| {
            let scope = Scope::new(&scoped.name);
            match &scoped.version {
                Some(version) => scope.version(version),
                None => scope,
            }
        })
    }
}

/// A collector's address for one signal, how what is sent to it is
/// written, and the headers each request to it carries. Its address and
/// its headers are secrets: it shows its encoding and its host alone.
#[derive(Clone)]
pub struct Endpoint {
    endpoint: lunarlight_trace::Endpoint,
}

/// An endpoint, as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    encoding: String,
    signal: Option<String>,
    url: Written,
    #[serde(default)]
    headers: Vec<(String, usize)>,
}

impl Endpoint {
    /// The endpoint `given` writes, as JSON:
    ///
    /// ```text
    /// { "encoding": "protobuf", "url": [{ "secret": 0 }], "headers": [["authorization", 1]] }
    /// ```
    ///
    /// `encoding` is `json`, `protobuf` or `grpc`, which names the `signal`
    /// it sends, `traces`, `metrics` or `logs`, beside it, as its path is
    /// the signal's. `url` is the whole address, which over gRPC is the
    /// collector's origin, as a text a secret's handle is a piece of, and
    /// each header's value is the secret at its place in `secrets`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `given` is not JSON of that
    /// shape, names an encoding or a signal there is not, or a secret the
    /// call was not handed, or one that is not UTF-8.
    pub fn new(given: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let given: Given = read(given)?;
        let encoding = Encoding::ALL
            .into_iter()
            .find(|encoding| encoding.name() == given.encoding)
            .ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    "the encoding is none of json, protobuf and grpc",
                )
            })?;
        let url = text(given.url, secrets)?;
        let mut endpoint = match (encoding, given.signal) {
            (Encoding::Grpc, Some(signal)) => {
                lunarlight_trace::Endpoint::grpc(url, self::signal(&signal)?)
            }
            (Encoding::Json, None) => lunarlight_trace::Endpoint::json(url),
            (Encoding::Protobuf, None) => lunarlight_trace::Endpoint::protobuf(url),
            _ => {
                return Err(Failure::new(
                    Failure::REQUEST,
                    "an endpoint names the signal it sends over grpc alone",
                ));
            }
        };
        for (name, place) in given.headers {
            endpoint = endpoint.header(&name, whole(secrets, place)?);
        }
        Ok(Self { endpoint })
    }

    /// The host its address names, without its port: the one part of it
    /// that is shown.
    #[must_use]
    pub fn host(&self) -> &str {
        self.endpoint.host()
    }
}

/// Its encoding and its host alone.
impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.endpoint, f)
    }
}

/// The signal `name` names.
fn signal(name: &str) -> Result<Signal, Failure> {
    Signal::ALL
        .into_iter()
        .find(|signal| signal.name() == name)
        .ok_or_else(|| {
            Failure::new(
                Failure::REQUEST,
                "the signal is none of traces, metrics and logs",
            )
        })
}

/// Records taken from a tracer, a logger or a meter, written as the
/// request that sends them, its address and headers the handles they were
/// handed in as. It shows what and how many it sends, and its host.
pub struct Export {
    engine: lunarlight_trace::Export,
    host: String,
    request: Json,
    secrets: Vec<Secret>,
}

impl Export {
    /// The export the engine took, sent to `host`, its address and each
    /// header's value that holds a secret a handle of its own.
    fn of(export: lunarlight_trace::Export, host: &str) -> Self {
        let request = export.request();
        let mut secrets = Vec::new();
        let mut held = |value: &SecretText| -> Json {
            if value.holds_secret() {
                let place = secrets.len();
                secrets.push(Secret::of_text(value.expose().as_str().to_owned(), None));
                json!([{ "secret": place }])
            } else {
                json!(value.expose().as_str())
            }
        };
        let url = held(&request.url);
        let headers: Vec<Json> = request
            .headers
            .iter()
            .map(|(name, value)| json!([name, held(value)]))
            .collect();
        let request = json!({
            "method": request.method.as_str(),
            "url": url,
            "headers": headers,
            "most": request.most,
        });
        Self {
            engine: export,
            host: host.to_owned(),
            request,
            secrets,
        }
    }

    /// What it sends: `traces`, `metrics` or `logs`.
    #[must_use]
    pub const fn signal(&self) -> &'static str {
        self.engine.signal().name()
    }

    /// How many records it sends: spans, data points or log records.
    #[must_use]
    pub const fn records(&self) -> usize {
        self.engine.records()
    }

    /// The request that sends them, as JSON, as the module's doc writes it.
    #[must_use]
    pub fn request(&self) -> String {
        written(&self.request)
    }

    /// The secrets the request names by their place.
    #[must_use]
    pub fn secrets(&self) -> &[Secret] {
        &self.secrets
    }

    /// The body the request sends.
    #[must_use]
    pub fn body(&self) -> &[u8] {
        &self.engine.request().body
    }

    /// The host it is sent to.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }
}

/// What and how many it sends, and its host, as the engine's export shows
/// them: its address and its headers may each carry a credential.
impl fmt::Debug for Export {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.engine, f)
    }
}

/// What a collector answered, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, untagged)]
enum Answered {
    Response {
        status: u16,
        #[serde(default)]
        headers: Vec<(String, String)>,
    },
    Unanswered {
        unanswered: String,
    },
}

/// What a collector answered, `answer` as the module's doc writes it, its
/// body `body`.
fn answer(answer: &str, body: &[u8]) -> Result<Result<Response, HttpError>, Failure> {
    Ok(match read(answer)? {
        Answered::Response { status, headers } => Ok(Response::new(
            status,
            Headers::received(headers),
            body.to_vec(),
        )),
        Answered::Unanswered { unanswered } => {
            let why = UnansweredKind::ALL
                .into_iter()
                .find(|why| why.name() == unanswered)
                .ok_or_else(|| {
                    Failure::new(
                        Failure::REQUEST,
                        "the way a request went unanswered is none of unsendable, refused, unconnected, broken and timed_out",
                    )
                })?;
            Err(HttpError::new(
                why,
                &SecretText::default(),
                "the host's client answered so",
            ))
        }
    })
}

/// An export's refusal, as the host is told it.
fn refused(error: &ExportError) -> Failure {
    let failure = Failure::new(error.kind(), error)
        .with("records", error.records())
        .with("may_pass", error.may_pass());
    match error {
        ExportError::Refused { status, .. } => failure.with("status", *status),
        ExportError::Failed { status, .. } => failure.with("status", *status),
        _ => failure,
    }
}

/// `counts` as a host is answered them.
fn counted(counts: Counts) -> String {
    written(&json!({
        "ended": counts.ended,
        "dropped": counts.dropped,
        "undrawn": counts.undrawn,
        "sent": counts.sent,
        "rejected": counts.rejected,
        "failed": counts.failed,
    }))
}

/// The host's clock and random bytes, as one that cannot be called back
/// hands them over: told before each call that reads them, one call at a
/// time.
#[derive(Default)]
struct Host {
    told: Told,
    drawn: Mutex<Vec<u8>>,
    turn: Mutex<()>,
}

impl Host {
    /// What `work` answers, the clock told `now` while it works.
    fn at<T>(&self, now: f64, work: impl FnOnce() -> T) -> T {
        // Nothing that holds the lock can panic, so a poisoned lock holds
        // what it held.
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        self.told.set(now);
        work()
    }

    /// The clock it is told.
    fn clock(&self) -> Read<impl Fn() -> f64 + Send + Sync + 'static> {
        let told = self.told.clone();
        Read(move || told.now())
    }

    /// The bytes the host handed, as many as were asked for.
    fn drawn(&self) -> std::sync::MutexGuard<'_, Vec<u8>> {
        self.drawn.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The random bytes the host handed with the span being begun.
struct Drawn(Arc<Host>);

impl Random for Drawn {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let mut drawn = self.0.drawn();
        if drawn.len() < bytes.len() {
            return Err(RandomError::Unavailable {
                detail: "the host handed too few random bytes".to_owned(),
            });
        }
        let taken: Vec<u8> = drawn.drain(..bytes.len()).collect();
        bytes.copy_from_slice(&taken);
        Ok(())
    }
}

/// What begins spans and keeps them until the host sends them. It shows
/// what came of its spans so far, and how many it holds.
pub struct Tracer {
    engine: lunarlight_trace::Tracer,
    host: Arc<Host>,
    sent_to: String,
}

impl Tracer {
    /// The tracer `described` configures, as the module's doc writes it,
    /// sending its spans to `endpoint`, each text through `redactor`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `described` is not JSON of
    /// that shape.
    pub fn new(described: &str, endpoint: &Endpoint, redactor: &Redactor) -> Result<Self, Failure> {
        let mut described = Described::read(described, "tracer")?;
        let mut tracing = lunarlight_trace::Tracing::new(
            &described.service,
            endpoint.endpoint.clone(),
            redactor.engine().clone(),
        );
        for (key, value) in described.resource()? {
            tracing = tracing.resource(&key, value);
        }
        tracing = tracing.limits(described.limits()).scope(described.scope());
        if described.restarting {
            tracing = tracing.restarting();
        }
        let host = Arc::new(Host::default());
        let tracer = tracing.start(host.clock(), Drawn(Arc::clone(&host)));
        let sent_to = endpoint.host().to_owned();
        Ok(Self {
            engine: tracer,
            host,
            sent_to,
        })
    }

    /// A span, begun at `now` as `begun` says, as JSON:
    ///
    /// ```text
    /// { "name": "GET /notes", "kind": "server", "parent": { "traceparent": … } }
    /// ```
    ///
    /// its kind `internal`, `server`, `client`, `producer` or `consumer`,
    /// and its parent a context as the module's doc writes it, or `null`
    /// for the first span of a trace of its own. Its ids are drawn from
    /// `random`. None where `random` holds too few bytes, which is counted.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `begun` is not JSON of that
    /// shape, or of the kind its parent's `traceparent` or `tracestate` is
    /// refused for.
    pub fn begin(&self, begun: &str, random: &[u8], now: f64) -> Result<Option<Span>, Failure> {
        let begun: Begun = read(begun)?;
        let kind = Kind::ALL
            .into_iter()
            .find(|kind| kind.name() == begun.kind)
            .ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    "the kind is none of internal, server, client, producer and consumer",
                )
            })?;
        let parent = begun.parent.map(context).transpose()?;
        let span = self.host.at(now, || {
            *self.host.drawn() = random.to_vec();
            let span = self.engine.begin(&begun.name, kind, parent.as_ref());
            self.host.drawn().clear();
            span
        });
        Ok(span.map(|span| Span {
            context: span.context().clone(),
            held: Mutex::new(Some(span)),
            host: Arc::clone(&self.host),
        }))
    }

    /// The context of the trace a request carries on, its `headers`
    /// `[[name, value], …]` as JSON: as the module's doc writes it, or
    /// `null` where it carries none, or the tracer is restarting every
    /// trace.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `headers` is not JSON of that
    /// shape.
    pub fn carried_on(&self, headers: &str) -> Result<String, Failure> {
        let headers: Vec<(String, String)> = read(headers)?;
        Ok(written(
            &self.engine.carried_on(headers).as_ref().map(shown),
        ))
    }

    /// What came of every span so far, as JSON: `{ "ended", "dropped",
    /// "undrawn", "sent", "rejected", "failed" }`.
    #[must_use]
    pub fn counts(&self) -> String {
        counted(self.engine.counts())
    }

    /// How many spans have ended and are held, not sent yet.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.engine.pending()
    }

    /// Whether what is held is due to be sent at `now`.
    #[must_use]
    pub fn due(&self, now: f64) -> bool {
        self.host.at(now, || self.engine.due())
    }

    /// The oldest spans held, a batch of them, written as the request that
    /// sends them; none where none is held.
    #[must_use]
    pub fn take(&self) -> Option<Export> {
        self.engine
            .take()
            .map(|export| Export::of(export, &self.sent_to))
    }

    /// Counts what the collector answered of the `records` spans an export
    /// sent, `answer` and `body` as the module's doc writes them, and gives
    /// how many it took.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the export's kind, `unanswered`, `refused` or
    /// `failed`, where the collector did not take them, or of kind
    /// `request` where `answer` is not JSON of its shape.
    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        let answer = self::answer(answer, body)?;
        self.engine
            .settle(records, &answer)
            .map_err(|error| refused(&error))
    }
}

/// What came of its spans, and how many it holds.
impl fmt::Debug for Tracer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.engine, f)
    }
}

/// A span, as a host begins one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Begun {
    name: String,
    kind: String,
    parent: Option<Handed>,
}

/// One piece of work a tracer began. What it is told is kept once it
/// ends; nothing is told it after. It shows its context and whether it is
/// recording, and nothing it was told.
pub struct Span {
    context: SpanContext,
    held: Mutex<Option<lunarlight_trace::Span>>,
    host: Arc<Host>,
}

impl Span {
    /// Its context, as the module's doc writes it.
    #[must_use]
    pub fn context(&self) -> String {
        written(&shown(&self.context))
    }

    /// Whether what it is told is kept: it has not ended, and its trace is
    /// sampled.
    #[must_use]
    pub fn is_recording(&self) -> bool {
        self.with(|span| span.is_recording()).unwrap_or(false)
    }

    /// Names it `name`, in place of the name it was begun with.
    pub fn name(&self, name: &str) {
        self.with(|span| span.name(name));
    }

    /// Says each of `attributes`, a JSON list as the module's doc writes
    /// them, of it.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `attributes` is not JSON of
    /// that shape.
    pub fn set(&self, attributes: &str) -> Result<(), Failure> {
        let attributes = self::attributes(attributes)?;
        self.with(|span| {
            for (key, value) in attributes {
                span.set(key, value);
            }
        });
        Ok(())
    }

    /// Says how it went, `status` as JSON: `"unset"`, `"ok"` or
    /// `{ "error": "words" }`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `status` is none of those.
    pub fn status(&self, status: &str) -> Result<(), Failure> {
        let status = match read(status)? {
            Stated::Code(code) if code == "unset" => Status::Unset,
            Stated::Code(code) if code == "ok" => Status::Ok,
            Stated::Error { error } => Status::Error(error),
            Stated::Code(_) => {
                return Err(Failure::new(
                    Failure::REQUEST,
                    "a status is unset, ok or { error }",
                ));
            }
        };
        self.with(|span| span.status(status));
        Ok(())
    }

    /// Ends it at `now`, keeping it to be sent where its trace is sampled.
    /// It is ended once: what is told it after is not kept.
    pub fn end(&self, now: f64) {
        let ended = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(span) = ended {
            self.host.at(now, || span.end());
        }
    }

    /// What `work` answers of the span, where it has not ended.
    fn with<T>(&self, work: impl FnOnce(&mut lunarlight_trace::Span) -> T) -> Option<T> {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
            .map(work)
    }
}

/// Its context, and whether it is recording.
impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Span")
            .field("context", &self.context)
            .field("recording", &self.is_recording())
            .finish_non_exhaustive()
    }
}

/// A status, as a host writes one.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Stated {
    Code(String),
    Error { error: String },
}

/// What counts and measures a service's work, read at the time the host
/// tells it. It shows its temporality, how many instruments it holds and
/// what came of what it sent.
pub struct Meter {
    meter: lunarlight_trace::Meter,
    host: Arc<Host>,
}

impl Meter {
    /// The meter `described` configures, as the module's doc writes it,
    /// started at `now`, each text through `redactor`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `described` is not JSON of
    /// that shape, or names a temporality there is not.
    pub fn new(described: &str, redactor: &Redactor, now: f64) -> Result<Self, Failure> {
        let mut described = Described::read(described, "meter")?;
        let named = described.temporality.as_deref().unwrap_or_default();
        let temporality = Temporality::ALL
            .into_iter()
            .find(|temporality| temporality.name() == named)
            .ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    "the temporality is none of delta and cumulative",
                )
            })?;
        let mut metering = lunarlight_trace::Metering::new(
            &described.service,
            redactor.engine().clone(),
            temporality,
        );
        for (key, value) in described.resource()? {
            metering = metering.resource(&key, value);
        }
        let metering = metering.limits(described.limits()).scope(described.scope());
        let host = Arc::new(Host::default());
        let meter = host.at(now, || metering.start(host.clock()));
        Ok(Self { meter, host })
    }

    /// The counter `name`, which `description` says and which counts in
    /// `unit`. Asked for again by the same name, the meter hands out the
    /// same one.
    #[must_use]
    pub fn counter(&self, name: &str, description: &str, unit: &str) -> Counter {
        Counter(self.meter.counter(name, description, unit))
    }

    /// The histogram `name`, which `description` says and which measures in
    /// `unit`, its buckets bounded by `bounds`, a JSON list of numbers, or
    /// `null` for the default bounds. Asked for again by the same name, the
    /// meter hands out the same one, with the bounds it was first given.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `bounds` is not JSON of that
    /// shape.
    pub fn histogram(
        &self,
        name: &str,
        description: &str,
        unit: &str,
        bounds: &str,
    ) -> Result<Histogram, Failure> {
        let bounds: Option<Vec<f64>> = read(bounds)?;
        let bounds = bounds.unwrap_or_else(|| lunarlight_trace::DEFAULT_BOUNDS.to_vec());
        Ok(Histogram(self.meter.histogram(
            name,
            description,
            unit,
            &bounds,
        )))
    }

    /// Every metric read at `now`, written as the request that sends it to
    /// `endpoint`; none where there is no point to send. Of a meter whose
    /// temporality is delta, reading starts the next interval.
    #[must_use]
    pub fn take(&self, endpoint: &Endpoint, now: f64) -> Option<Export> {
        self.host
            .at(now, || self.meter.take(&endpoint.endpoint))
            .map(|export| Export::of(export, endpoint.host()))
    }

    /// Counts what the collector answered of the `records` points an
    /// export sent, as [`Tracer::settle`] does.
    ///
    /// # Errors
    ///
    /// As [`Tracer::settle`].
    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        let answer = self::answer(answer, body)?;
        self.meter
            .settle(records, &answer)
            .map_err(|error| refused(&error))
    }

    /// What came of every point so far, as [`Tracer::counts`] writes it.
    #[must_use]
    pub fn counts(&self) -> String {
        counted(self.meter.counts())
    }

    /// Every metric as Prometheus' text, read at `now`, counted from when
    /// the meter started.
    #[must_use]
    pub fn prometheus(&self, now: f64) -> String {
        self.host.at(now, || self.meter.prometheus())
    }
}

/// Its temporality, how many instruments it holds, and what came of what
/// it sent.
impl fmt::Debug for Meter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.meter, f)
    }
}

/// A sum that only ever grows, told by its attributes. It shows its name.
pub struct Counter(lunarlight_trace::Counter);

impl Counter {
    /// Adds `value` to the sum of the set `attributes`, a JSON list as the
    /// module's doc writes them.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `attributes` is not JSON of
    /// that shape.
    pub fn add(&self, value: u64, attributes: &str) -> Result<(), Failure> {
        self.0.add(value, self::attributes(attributes)?);
        Ok(())
    }
}

/// Its name.
impl fmt::Debug for Counter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// What is measured of each piece of work, in buckets, told by its
/// attributes. It shows its name.
pub struct Histogram(lunarlight_trace::Histogram);

impl Histogram {
    /// Counts `value` in the buckets of the set `attributes`, a JSON list
    /// as the module's doc writes them. A value that is no number, or is
    /// infinite, is passed over.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `attributes` is not JSON of
    /// that shape.
    pub fn record(&self, value: f64, attributes: &str) -> Result<(), Failure> {
        self.0.record(value, self::attributes(attributes)?);
        Ok(())
    }
}

/// Its name.
impl fmt::Debug for Histogram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// What writes a service's log records and keeps them until the host sends
/// them. It shows what came of its records so far, and how many it holds.
pub struct Logger {
    engine: lunarlight_trace::Logger,
    host: Arc<Host>,
    sent_to: String,
}

/// A record, as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Emitted {
    severity: String,
    body: String,
    #[serde(default)]
    attributes: Vec<Attribute>,
    context: Option<Handed>,
}

impl Logger {
    /// The logger `described` configures, as the module's doc writes it,
    /// sending its records to `endpoint`, each text through `redactor`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `described` is not JSON of
    /// that shape.
    pub fn new(described: &str, endpoint: &Endpoint, redactor: &Redactor) -> Result<Self, Failure> {
        let mut described = Described::read(described, "logger")?;
        let mut logging = lunarlight_trace::Logging::new(
            &described.service,
            endpoint.endpoint.clone(),
            redactor.engine().clone(),
        );
        for (key, value) in described.resource()? {
            logging = logging.resource(&key, value);
        }
        let logging = logging.limits(described.limits()).scope(described.scope());
        let host = Arc::new(Host::default());
        let logger = logging.start(host.clock());
        let sent_to = endpoint.host().to_owned();
        Ok(Self {
            engine: logger,
            host,
            sent_to,
        })
    }

    /// Writes the record `emitted` says at `now`, as JSON:
    ///
    /// ```text
    /// { "severity": "warn", "body": "…", "attributes": [], "context": { "traceparent": … } }
    /// ```
    ///
    /// its severity `trace`, `debug`, `info`, `warn`, `error` or `fatal`,
    /// and its context that of the span it was written in, where it was.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `emitted` is not JSON of that
    /// shape, or of the kind its context's `traceparent` or `tracestate` is
    /// refused for.
    pub fn emit(&self, emitted: &str, now: f64) -> Result<(), Failure> {
        let emitted: Emitted = read(emitted)?;
        let severity = Severity::ALL
            .into_iter()
            .find(|severity| severity.name() == emitted.severity)
            .ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    "the severity is none of trace, debug, info, warn, error and fatal",
                )
            })?;
        let attributes: Vec<(String, Value)> = emitted
            .attributes
            .into_iter()
            .map(Attribute::told)
            .collect::<Result<_, _>>()?;
        let context = emitted.context.map(context).transpose()?;
        self.host.at(now, || {
            self.engine
                .emit(severity, &emitted.body, attributes, context.as_ref());
        });
        Ok(())
    }

    /// What came of every record so far, as [`Tracer::counts`] writes it.
    #[must_use]
    pub fn counts(&self) -> String {
        counted(self.engine.counts())
    }

    /// How many records are held, not sent yet.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.engine.pending()
    }

    /// Whether what is held is due to be sent at `now`.
    #[must_use]
    pub fn due(&self, now: f64) -> bool {
        self.host.at(now, || self.engine.due())
    }

    /// The oldest records held, a batch of them, written as the request
    /// that sends them; none where none is held.
    #[must_use]
    pub fn take(&self) -> Option<Export> {
        self.engine
            .take()
            .map(|export| Export::of(export, &self.sent_to))
    }

    /// Counts what the collector answered of the `records` records an
    /// export sent, as [`Tracer::settle`] does.
    ///
    /// # Errors
    ///
    /// As [`Tracer::settle`].
    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        let answer = self::answer(answer, body)?;
        self.engine
            .settle(records, &answer)
            .map_err(|error| refused(&error))
    }
}

/// What came of its records, and how many it holds.
impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.engine, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "hunter2-token";
    const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

    /// The redactor of the rules that ship.
    fn redactor() -> Redactor {
        Redactor::new("{}", &[]).unwrap()
    }

    /// The URL of a collector that lets a service in by the token in its
    /// query, and the key in its header, each a handle.
    fn secrets() -> [Secret; 2] {
        let url = format!("https://user:pass@collector.example:4318/v1/traces?token={TOKEN}");
        [
            Secret::new(url.as_bytes(), Some("COLLECTOR")),
            Secret::new(format!("Bearer {TOKEN}").as_bytes(), None),
        ]
    }

    /// An endpoint of `encoding`, its address and its header each secret.
    fn endpoint(given: &str) -> Endpoint {
        let [url, key] = secrets();
        Endpoint::new(given, &[&url, &key]).unwrap()
    }

    fn json_endpoint() -> Endpoint {
        endpoint(
            r#"{ "encoding": "json", "url": [{ "secret": 0 }], "headers": [["authorization", 1]] }"#,
        )
    }

    /// The failure `answer` is, as its kind and its message.
    fn failed<T: fmt::Debug>(answer: Result<T, Failure>) -> (&'static str, String) {
        let failure = answer.unwrap_err();
        (failure.kind, failure.message)
    }

    fn tracer(described: &str) -> Tracer {
        Tracer::new(described, &json_endpoint(), &redactor()).unwrap()
    }

    #[test]
    fn a_header_of_trace_context_is_read_or_refused_by_its_kind() {
        let read: Json = serde_json::from_str(&traceparent(PARENT).unwrap()).unwrap();
        assert_eq!(read["written"], PARENT);
        assert_eq!(failed(traceparent("x")).0, "malformed");
        let state: Json = serde_json::from_str(&tracestate(r#"["a=1", "b=2"]"#).unwrap()).unwrap();
        assert_eq!(
            state,
            json!({ "members": [["a", "1"], ["b", "2"]], "written": "a=1,b=2" })
        );
        assert_eq!(failed(tracestate(r#"["A=1"]"#)).0, "key");
        assert_eq!(failed(tracestate("{}")).0, "request");
        assert_eq!(received("[]").unwrap(), "null");
        assert_eq!(failed(received("{}")).0, "request");
    }

    #[test]
    fn a_context_is_carried_on_as_it_was_handed_back() {
        let handed = format!(r#"{{ "traceparent": "{PARENT}", "tracestate": "a=1" }}"#);
        assert_eq!(
            carried(&handed).unwrap(),
            format!(r#"[["traceparent","{PARENT}"],["tracestate","a=1"]]"#)
        );
        let plain = format!(r#"{{ "traceparent": "{PARENT}" }}"#);
        assert_eq!(
            carried(&plain).unwrap(),
            format!(r#"[["traceparent","{PARENT}"]]"#)
        );
        assert_eq!(failed(carried(r#"{ "traceparent": "x" }"#)).0, "malformed");
        assert_eq!(
            failed(carried(r#"{ "traceparent": "x", "tracestate": "A" }"#)).0,
            "malformed"
        );
        let unread = format!(r#"{{ "traceparent": "{PARENT}", "tracestate": "A=1" }}"#);
        assert_eq!(failed(carried(&unread)).0, "key");
        assert_eq!(failed(carried("[]")).0, "request");
    }

    #[test]
    fn an_endpoint_and_its_exports_show_the_host_alone() {
        let endpoint = json_endpoint();
        assert_eq!(endpoint.host(), "collector.example");
        let shown = format!("{endpoint:?}");
        assert_eq!(
            shown,
            r#"Endpoint { encoding: Json, host: "collector.example", .. }"#
        );
        let tracer = Tracer::new(r#"{ "service": "notes" }"#, &endpoint, &redactor()).unwrap();
        let span = tracer
            .begin(
                r#"{ "name": "work", "kind": "internal" }"#,
                &[7; 24],
                1000.0,
            )
            .unwrap()
            .unwrap();
        span.end(1001.0);
        let export = tracer.take().unwrap();
        assert_eq!(
            (export.signal(), export.records(), export.host()),
            ("traces", 1, "collector.example")
        );
        let request: Json = serde_json::from_str(&export.request()).unwrap();
        assert_eq!(
            request,
            json!({
                "method": "POST",
                "url": [{ "secret": 0 }],
                "headers": [
                    ["content-type", "application/json"],
                    ["authorization", [{ "secret": 1 }]],
                ],
                "most": 65536,
            })
        );
        let held: Vec<&[u8]> = export.secrets().iter().map(Secret::expose).collect();
        let [url, key] = secrets();
        assert_eq!(held, [url.expose(), key.expose()]);
        assert_ne!(export.body(), b"");
        for shown in [
            format!("{export:?}"),
            format!("{tracer:?}"),
            format!("{span:?}"),
            export.request(),
            format!("{:?}", export.secrets()),
        ] {
            for hidden in [TOKEN, "user", "pass", "4318", "/v1/traces"] {
                assert!(!shown.contains(hidden), "{shown} shows {hidden}");
            }
        }
        assert_eq!(
            format!("{export:?}"),
            r#"Export { signal: Traces, records: 1, host: "collector.example", .. }"#
        );
    }

    #[test]
    fn an_endpoint_over_grpc_names_its_signal_and_no_other_does() {
        let grpc = endpoint(
            r#"{ "encoding": "grpc", "signal": "logs", "url": "https://collector.example:4317" }"#,
        );
        let logger = Logger::new(r#"{ "service": "notes" }"#, &grpc, &redactor()).unwrap();
        logger
            .emit(r#"{ "severity": "info", "body": "hello" }"#, 1.0)
            .unwrap();
        // The whole address is a secret, however it was handed over.
        let export = logger.take().unwrap();
        let request: Json = serde_json::from_str(&export.request()).unwrap();
        assert_eq!(request["url"], json!([{ "secret": 0 }]));
        assert_eq!(
            export.secrets()[0].expose(),
            b"https://collector.example:4317/opentelemetry.proto.collector.logs.v1.LogsService/Export"
        );
        let [url, key] = secrets();
        let refused = |given: &str| failed(Endpoint::new(given, &[&url, &key]));
        let unsaid = "an endpoint names the signal it sends over grpc alone";
        assert_eq!(refused(r#"{ "encoding": "grpc", "url": "x" }"#).1, unsaid);
        assert_eq!(
            refused(r#"{ "encoding": "json", "signal": "logs", "url": "x" }"#).1,
            unsaid
        );
        assert_eq!(
            refused(r#"{ "encoding": "grpc", "signal": "spans", "url": "x" }"#).1,
            "the signal is none of traces, metrics and logs"
        );
        assert_eq!(
            refused(r#"{ "encoding": "xml", "url": "x" }"#).1,
            "the encoding is none of json, protobuf and grpc"
        );
        assert_eq!(
            refused(r#"{ "encoding": "json", "url": [{ "secret": 2 }] }"#).0,
            "request"
        );
        assert_eq!(
            refused(r#"{ "encoding": "json", "url": "x", "headers": [["a", 2]] }"#).0,
            "request"
        );
        assert_eq!(refused("[]").0, "request");
        let protobuf =
            endpoint(r#"{ "encoding": "protobuf", "url": "https://collector.example" }"#);
        assert_eq!(
            format!("{protobuf:?}"),
            r#"Endpoint { encoding: Protobuf, host: "collector.example", .. }"#
        );
    }

    #[test]
    fn a_span_says_what_it_is_until_it_ends() {
        let described = r#"{
            "service": "notes",
            "resource": [{ "key": "version", "text": "1" }],
            "limits": { "records": 4, "batch": 2, "attributes": 8, "value": 64, "wait_ms": 10, "series": 3 },
            "scope": { "name": "mine", "version": "1.0" }
        }"#;
        let tracer = tracer(described);
        let parent = format!(r#"{{ "traceparent": "{PARENT}", "tracestate": "a=1" }}"#);
        let begun = format!(r#"{{ "name": "work", "kind": "server", "parent": {parent} }}"#);
        let span = tracer.begin(&begun, &[1; 8], 1000.0).unwrap().unwrap();
        let context: Json = serde_json::from_str(&span.context()).unwrap();
        assert_eq!(context["trace_id"], "0af7651916cd43dd8448eb211c80319c");
        assert_eq!(context["span_id"], "0101010101010101");
        assert_eq!(
            (context["remote"].clone(), context["tracestate"].clone()),
            (json!(false), json!("a=1"))
        );
        assert!(span.is_recording());
        span.name("renamed");
        let attributes = r#"[
            { "key": "text", "text": "a" }, { "key": "int", "int": 1 }, { "key": "bool", "bool": true },
            { "key": "double", "double": 0.5 }, { "key": "nan", "double": "NaN" },
            { "key": "up", "double": "Infinity" }, { "key": "down", "double": "-Infinity" }
        ]"#;
        span.set(attributes).unwrap();
        assert_eq!(
            failed(span.set(r#"[{ "key": "x", "double": "many" }]"#)).1,
            "a double is a number, NaN, Infinity or -Infinity"
        );
        assert_eq!(
            failed(span.set(r#"[{ "key": "x", "int": 1, "bool": true }]"#)).1,
            "an attribute gives one of text, int, bool and double"
        );
        assert_eq!(failed(span.set("{}")).0, "request");
        for status in [r#""unset""#, r#""ok""#, r#"{ "error": "broke" }"#] {
            span.status(status).unwrap();
        }
        assert_eq!(
            failed(span.status(r#""bad""#)).1,
            "a status is unset, ok or { error }"
        );
        assert_eq!(failed(span.status("1")).0, "request");
        assert!(format!("{span:?}").contains("recording: true"));
        span.end(1005.0);
        span.end(1006.0);
        span.name("late");
        span.set("[]").unwrap();
        span.status(r#""ok""#).unwrap();
        assert!(!span.is_recording());
        assert_eq!(tracer.pending(), 1);
        // A child of a span begun here is a child of one that is not remote.
        let local = span.context();
        let child = format!(r#"{{ "name": "child", "kind": "internal", "parent": {local} }}"#);
        let made = tracer.begin(&child, &[2; 8], 1010.0).unwrap().unwrap();
        made.end(1011.0);
        let body: Json = serde_json::from_slice(tracer.take().unwrap().body()).unwrap();
        let spans = &body["resourceSpans"][0]["scopeSpans"][0]["spans"];
        assert_eq!(
            (spans[0]["flags"].clone(), spans[1]["flags"].clone()),
            (json!(769), json!(257))
        );
        assert_eq!(spans[0]["name"], "renamed");
    }

    #[test]
    fn a_span_is_begun_of_a_kind_with_enough_random_bytes() {
        let tracer = tracer(r#"{ "service": "notes", "restarting": true }"#);
        let refused = |begun: &str| failed(tracer.begin(begun, &[1; 24], 1.0));
        assert_eq!(
            refused(r#"{ "name": "x", "kind": "worker" }"#).1,
            "the kind is none of internal, server, client, producer and consumer"
        );
        assert_eq!(
            refused(r#"{ "name": "x", "kind": "server", "parent": { "traceparent": "x" } }"#).0,
            "malformed"
        );
        assert_eq!(refused("[]").0, "request");
        assert!(
            tracer
                .begin(r#"{ "name": "x", "kind": "client" }"#, &[1; 23], 1.0)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            serde_json::from_str::<Json>(&tracer.counts()).unwrap(),
            json!({ "ended": 0, "dropped": 0, "undrawn": 1, "sent": 0, "rejected": 0, "failed": 0 })
        );
        let headers = format!(r#"[["traceparent", "{PARENT}"]]"#);
        assert_eq!(tracer.carried_on(&headers).unwrap(), "null");
        assert_eq!(failed(tracer.carried_on("{}")).0, "request");
        let carrying = self::tracer(r#"{ "service": "notes" }"#);
        let carried: Json = serde_json::from_str(&carrying.carried_on(&headers).unwrap()).unwrap();
        assert_eq!(carried["remote"], true);
        assert!(!carrying.due(1.0));
        assert!(carrying.take().is_none());
    }

    #[test]
    fn a_configuration_holds_what_its_own_reads_alone() {
        let endpoint = json_endpoint();
        let redactor = redactor();
        let refused = |described: &str| failed(Tracer::new(described, &endpoint, &redactor));
        assert_eq!(
            refused(r#"{ "service": "notes", "temporality": "delta" }"#).1,
            "a tracer reads what is its own alone: restarting is a tracer's, and a meter names its temporality"
        );
        assert_eq!(
            refused(r#"{ "service": "notes", "resource": [{ "key": "x" }] }"#).0,
            "request"
        );
        assert_eq!(refused("[]").0, "request");
        let logged = |described: &str| failed(Logger::new(described, &endpoint, &redactor));
        assert_eq!(
            logged(r#"{ "service": "notes", "restarting": true }"#).0,
            "request"
        );
        assert_eq!(
            logged(r#"{ "service": "notes", "resource": [{ "key": "x" }] }"#).0,
            "request"
        );
        let metered = |described: &str| failed(Meter::new(described, &redactor, 1.0));
        assert_eq!(metered(r#"{ "service": "notes" }"#).0, "request");
        assert_eq!(
            metered(r#"{ "service": "notes", "temporality": "weekly" }"#).1,
            "the temporality is none of delta and cumulative"
        );
        assert_eq!(
            metered(
                r#"{ "service": "notes", "temporality": "delta", "resource": [{ "key": "x" }] }"#
            )
            .0,
            "request"
        );
    }

    /// A tracer that took two spans, and settles what took them with
    /// `answer`, its body `body`.
    fn settled(answer: &str, body: &[u8]) -> Result<usize, Failure> {
        let tracer = tracer(r#"{ "service": "notes" }"#);
        for name in ["one", "two"] {
            let begun = format!(r#"{{ "name": "{name}", "kind": "internal" }}"#);
            tracer
                .begin(&begun, &[3; 24], 1.0)
                .unwrap()
                .unwrap()
                .end(2.0);
        }
        let export = tracer.take().unwrap();
        tracer.settle(export.records(), answer, body)
    }

    #[test]
    fn a_collector_s_answer_is_counted_or_refused_by_its_kind() {
        assert_eq!(settled(r#"{ "status": 200 }"#, b"{}"), Ok(2));
        let partial = br#"{ "partialSuccess": { "rejectedSpans": 1 } }"#;
        assert_eq!(
            settled(r#"{ "status": 200, "headers": [] }"#, partial),
            Ok(1)
        );
        let refused = settled(r#"{ "status": 503 }"#, b"").unwrap_err();
        assert_eq!(
            (refused.kind, refused.message.as_str()),
            (
                "refused",
                "the collector answered 503, and 2 spans were lost"
            )
        );
        assert_eq!(
            refused.detail,
            serde_json::from_value::<serde_json::Map<String, Json>>(
                json!({ "records": 2, "may_pass": true, "status": 503 })
            )
            .unwrap()
        );
        let grpc = settled(
            r#"{ "status": 200, "headers": [["grpc-status", "3"]] }"#,
            b"",
        )
        .unwrap_err();
        assert_eq!(
            (
                grpc.kind,
                grpc.detail["status"].clone(),
                grpc.detail["may_pass"].clone()
            ),
            ("failed", json!(3), json!(false))
        );
        let unanswered = settled(r#"{ "unanswered": "timed_out" }"#, b"").unwrap_err();
        assert_eq!(
            (unanswered.kind, unanswered.message.as_str()),
            (
                "unanswered",
                "the collector did not answer (timed_out), and 2 spans were lost"
            )
        );
        assert!(!unanswered.detail.contains_key("status"));
        assert_eq!(
            failed(settled(r#"{ "unanswered": "lost" }"#, b"")).1,
            "the way a request went unanswered is none of unsendable, refused, unconnected, broken and timed_out"
        );
        assert_eq!(
            failed(settled(r#"{ "status": 200, "more": 1 }"#, b"")).0,
            "request"
        );
    }

    #[test]
    fn a_meter_counts_and_measures_and_sends_what_it_read() {
        let redactor = redactor();
        let described = r#"{ "service": "notes", "temporality": "cumulative", "scope": { "name": "mine" },
            "resource": [{ "key": "region", "text": "eu" }] }"#;
        let meter = Meter::new(described, &redactor, 1000.0).unwrap();
        let counter = meter.counter("requests", "", "");
        counter
            .add(2, r#"[{ "key": "route", "text": "/" }]"#)
            .unwrap();
        assert_eq!(failed(counter.add(1, "{}")).0, "request");
        let histogram = meter.histogram("sizes", "", "", "[1, 2]").unwrap();
        histogram.record(1.5, "[]").unwrap();
        assert_eq!(failed(histogram.record(1.0, "{}")).0, "request");
        drop(meter.histogram("spread", "", "", "null").unwrap());
        assert_eq!(failed(meter.histogram("bad", "", "", "{}")).0, "request");
        assert_eq!(
            meter.prometheus(2000.0),
            "# TYPE requests_total counter\nrequests_total{route=\"/\"} 2\n# TYPE sizes histogram\nsizes_bucket{le=\"1\"} 0\nsizes_bucket{le=\"2\"} 1\nsizes_bucket{le=\"+Inf\"} 1\nsizes_sum 1.5\nsizes_count 1\n"
        );
        let endpoint = endpoint(r#"{ "encoding": "protobuf", "url": [{ "secret": 0 }] }"#);
        let export = meter.take(&endpoint, 2000.0).unwrap();
        assert_eq!(
            (export.signal(), export.records(), export.host()),
            ("metrics", 2, "collector.example")
        );
        assert_eq!(meter.settle(2, r#"{ "status": 200 }"#, b""), Ok(2));
        assert_eq!(failed(meter.settle(2, "[]", b"")).0, "request");
        assert_eq!(
            failed(meter.settle(2, r#"{ "status": 500 }"#, b"")).0,
            "refused"
        );
        assert_eq!(
            serde_json::from_str::<Json>(&meter.counts()).unwrap()["sent"],
            2
        );
        for shown in [
            format!("{meter:?}"),
            format!("{counter:?}"),
            format!("{histogram:?}"),
        ] {
            assert!(!shown.contains("route"), "{shown}");
        }
        assert_eq!(format!("{counter:?}"), r#"Counter("requests")"#);
    }

    #[test]
    fn a_logger_keeps_each_record_in_the_span_it_was_written_in() {
        let logger = Logger::new(
            r#"{ "service": "notes", "limits": { "batch": 1 },
            "resource": [{ "key": "region", "text": "eu" }] }"#,
            &json_endpoint(),
            &redactor(),
        )
        .unwrap();
        let emitted = format!(
            r#"{{ "severity": "warn", "body": "password=hunter2", "attributes": [{{ "key": "a", "int": 1 }}], "context": {{ "traceparent": "{PARENT}" }} }}"#
        );
        logger.emit(&emitted, 5.0).unwrap();
        assert!(logger.due(5.0));
        assert_eq!(logger.pending(), 1);
        assert!(!format!("{logger:?}").contains("hunter2"));
        let refused = |emitted: &str| failed(logger.emit(emitted, 5.0));
        assert_eq!(
            refused(r#"{ "severity": "loud", "body": "x" }"#).1,
            "the severity is none of trace, debug, info, warn, error and fatal"
        );
        assert_eq!(
            refused(r#"{ "severity": "info", "body": "x", "attributes": [{ "key": "x" }] }"#).0,
            "request"
        );
        assert_eq!(
            refused(r#"{ "severity": "info", "body": "x", "context": { "traceparent": "x" } }"#).0,
            "malformed"
        );
        assert_eq!(refused("[]").0, "request");
        let export = logger.take().unwrap();
        let body = String::from_utf8(export.body().to_vec()).unwrap();
        assert!(!body.contains("hunter2"));
        assert!(body.contains(r#""traceId":"0af7651916cd43dd8448eb211c80319c""#));
        assert_eq!(logger.settle(1, r#"{ "status": 200 }"#, b"{}"), Ok(1));
        assert_eq!(failed(logger.settle(1, "[]", b"")).0, "request");
        assert_eq!(
            failed(logger.settle(1, r#"{ "status": 400 }"#, b"")).0,
            "refused"
        );
        assert_eq!(
            serde_json::from_str::<Json>(&logger.counts()).unwrap()["failed"],
            1
        );
    }
}

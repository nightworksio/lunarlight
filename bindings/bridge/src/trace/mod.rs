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
//!               "wait_ms": 5000, "series": 2000, "bytes": 8388608 },
//!   "scope": { "name": "notes-http", "version": "1.0.0" },
//!   "restarting": false }
//! ```
//!
//! `restarting` is a tracer's alone, and a meter's configuration names its
//! `temporality` beside them, `cumulative` or `delta`. An attribute is
//! `{ "key" }` with one of `text`, `int`, `bool` and `double`, or of
//! `texts`, `ints`, `bools` and `doubles`, a list of one of them; a double
//! that is no number of JSON's is written `"NaN"`, `"Infinity"` or
//! `"-Infinity"`. Every text passes through the
//! [`Redactor`](crate::redact::Redactor) each is made with.
//!
//! A host that cannot be called back tells each the time, `now`, an
//! [`Instant`], wherever it reads its clock, and how long a span lasted
//! as it ends it, which is finer than an instant; and hands the random
//! bytes a span's ids are drawn from with each span it begins,
//! twenty-four of them, of which a span with a parent draws eight. A span
//! begun with too few is not begun, and counted as `undrawn`.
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

mod export;
mod logger;
mod meter;
mod tracer;

use std::sync::{Arc, Mutex, PoisonError};

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_http::trace_context::{TRACEPARENT, TRACESTATE, TraceState, read_traceparent};
use lunarlight_http::{Headers, HttpError, Response, UnansweredKind};
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::SecretText;
use lunarlight_trace::{Counts, ExportError, Limits, Scope, SpanContext, Value};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::failure::{Failure, read, written};
use crate::given::never_null;
use crate::instant::Instant;
use crate::object::Object;

pub use export::{Endpoint, Export};
pub use logger::Logger;
pub use meter::{Counter, Histogram, Meter};
pub use tracer::{Span, Tracer};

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
    let read = read_traceparent(text)
        .map_err(|error| Failure::new(error.kind(), error).said_by(&error))?;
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
    let mut headers = vec![[TRACEPARENT.to_owned(), context.traceparent()]];
    if !context.state().is_empty() {
        headers.push([TRACESTATE.to_owned(), context.state().to_string()]);
    }
    Ok(written(&headers))
}

/// The state the header's values `values` say.
fn state(values: &[String]) -> Result<TraceState, Failure> {
    TraceState::read(values.iter().map(String::as_str))
        .map_err(|error| Failure::new(error.kind(), error).said_by(&error))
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
    let read = read_traceparent(&handed.traceparent)
        .map_err(|error| Failure::new(error.kind(), error).said_by(&error))?;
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
    #[serde(default, deserialize_with = "never_null")]
    text: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    int: Option<i64>,
    #[serde(default, deserialize_with = "never_null")]
    bool: Option<bool>,
    #[serde(default, deserialize_with = "never_null")]
    double: Option<Double>,
    #[serde(default, deserialize_with = "never_null")]
    texts: Option<Vec<String>>,
    #[serde(default, deserialize_with = "never_null")]
    ints: Option<Vec<i64>>,
    #[serde(default, deserialize_with = "never_null")]
    bools: Option<Vec<bool>>,
    #[serde(default, deserialize_with = "never_null")]
    doubles: Option<Vec<Double>>,
}

/// A double, a number of JSON's or the name of one that is none.
#[derive(Deserialize)]
#[serde(untagged)]
enum Double {
    Number(f64),
    Named(String),
}

impl Double {
    /// The double it writes.
    fn read(self) -> Result<f64, Failure> {
        match self {
            Self::Number(double) => Ok(double),
            Self::Named(name) => match name.as_str() {
                "NaN" => Ok(f64::NAN),
                "Infinity" => Ok(f64::INFINITY),
                "-Infinity" => Ok(f64::NEG_INFINITY),
                _ => Err(Failure::new(
                    Failure::REQUEST,
                    "a double is a number, NaN, Infinity or -Infinity",
                )),
            },
        }
    }
}

impl Attribute {
    /// Its key and its value.
    fn told(self) -> Result<(String, Value), Failure> {
        let read = |doubles: Vec<Double>| -> Result<Vec<f64>, Failure> {
            doubles.into_iter().map(Double::read).collect()
        };
        let doubles = self.doubles.map(read).transpose()?;
        let mut given = [
            self.text.map(Value::from),
            self.int.map(Value::from),
            self.bool.map(Value::from),
            self.double.map(Double::read).transpose()?.map(Value::from),
            self.texts.map(Value::from),
            self.ints.map(Value::from),
            self.bools.map(Value::from),
            doubles.map(Value::from),
        ]
        .into_iter()
        .flatten();
        let (Some(value), None) = (given.next(), given.next()) else {
            return Err(Failure::new(
                Failure::REQUEST,
                "an attribute gives one of text, int, bool and double, or a list of one of them",
            ));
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
    #[serde(default, deserialize_with = "never_null")]
    limits: Option<Object<Limited>>,
    #[serde(default, deserialize_with = "never_null")]
    scope: Option<Scoped>,
    #[serde(default)]
    restarting: bool,
    #[serde(default, deserialize_with = "never_null")]
    temporality: Option<String>,
}

/// The limits, as a host writes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Limited {
    #[serde(default, deserialize_with = "never_null")]
    records: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    batch: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    attributes: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    value: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    wait_ms: Option<u64>,
    #[serde(default, deserialize_with = "never_null")]
    series: Option<usize>,
    #[serde(default, deserialize_with = "never_null")]
    bytes: Option<usize>,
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
        if let Some(bytes) = self.bytes {
            limits = limits.bytes(bytes);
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
            .map_or_else(Limits::new, |Object(limits)| limits.limits())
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

/// What the engine's tracer, meter and logger each count an answer of
/// the collector's through.
trait Settles {
    fn settled(
        &self,
        records: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, ExportError>;
}

impl Settles for lunarlight_trace::Tracer {
    fn settled(
        &self,
        records: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, ExportError> {
        self.settle(records, answer)
    }
}

impl Settles for lunarlight_trace::Meter {
    fn settled(
        &self,
        records: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, ExportError> {
        self.settle(records, answer)
    }
}

impl Settles for lunarlight_trace::Logger {
    fn settled(
        &self,
        records: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, ExportError> {
        self.settle(records, answer)
    }
}

/// What the engine's tracer and logger hold until it is taken, a batch at
/// a time.
trait Queued {
    fn taken(&self) -> Option<lunarlight_trace::Export>;

    /// Whether what is held is due to be sent, by the clock it reads.
    fn is_due(&self) -> bool;
}

impl Queued for lunarlight_trace::Tracer {
    fn taken(&self) -> Option<lunarlight_trace::Export> {
        self.take()
    }

    fn is_due(&self) -> bool {
        self.due()
    }
}

impl Queued for lunarlight_trace::Logger {
    fn taken(&self) -> Option<lunarlight_trace::Export> {
        self.take()
    }

    fn is_due(&self) -> bool {
        self.due()
    }
}

/// The oldest records `queue` holds, a batch of them, written as the
/// request that sends them to the host `sent_to`; none where none is held.
fn take(queue: &impl Queued, sent_to: &str) -> Option<Export> {
    queue.taken().map(|export| Export::of(export, sent_to))
}

/// Whether what `queue` holds is due to be sent at `now`, which `host` tells
/// the clock it reads.
fn due(queue: &impl Queued, host: &Host, now: Instant) -> bool {
    host.at(now.timestamp(), || queue.is_due())
}

/// Counts what the collector answered of the `records` records an export
/// sent, `answer` and `body` as the module's doc writes them, and gives how
/// many it took.
fn settle(
    held: &impl Settles,
    records: usize,
    answer: &str,
    body: &[u8],
) -> Result<usize, Failure> {
    let answer = self::answer(answer, body)?;
    held.settled(records, &answer)
        .map_err(|error| refused(&error))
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
        .said_by(error)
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
    told: Mutex<Timestamp>,
    drawn: Mutex<Vec<u8>>,
    turn: Mutex<()>,
}

impl Host {
    /// What `work` answers, the clock told `now` while it works.
    fn at<T>(&self, now: Timestamp, work: impl FnOnce() -> T) -> T {
        // Nothing that holds the lock can panic, so a poisoned lock holds
        // what it held.
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        *self.told.lock().unwrap_or_else(PoisonError::into_inner) = now;
        work()
    }

    /// The bytes the host handed, as many as were asked for.
    fn drawn(&self) -> std::sync::MutexGuard<'_, Vec<u8>> {
        self.drawn.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The clock the host tells.
struct Telling(Arc<Host>);

impl Clock for Telling {
    fn now(&self) -> Timestamp {
        *self.0.told.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The random bytes the host handed with the span being begun.
struct Drawn(Arc<Host>);

impl Random for Drawn {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let mut drawn = self.0.drawn();
        if drawn.len() < bytes.len() {
            return Err(RandomError::TooFew);
        }
        let taken: Vec<u8> = drawn.drain(..bytes.len()).collect();
        bytes.copy_from_slice(&taken);
        Ok(())
    }
}

#[cfg(test)]
mod tests;

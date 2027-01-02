//! Layer 1, values: traces, metrics and logs as OpenTelemetry carries
//! them, each attribute through a redactor first, so that nothing a
//! service says of its work carries a credential.
//!
//! The crate reaches no runtime, and builds for both wasm32 targets: what
//! it holds leaves through the host's own client, a value of the
//! `lunarlight_http::Http` port, and its clock and random bytes are the
//! host's, through the ports of `lunarlight-clock` and `lunarlight-rand`.
//!
//! It names `lunarlight-http`, beside it, whose request an export is sent
//! as and whose headers a trace is read from and carried on in, and
//! `lunarlight-json`, the one way a string is quoted and a double is
//! written in JSON; neither names a component of its layer but
//! `lunarlight-problem`, which names none.
//!
//! # A service traced
//!
//! [`Tracing`] says how a service traces its work: its name, the collector
//! its spans are sent to, and the redactor every text of a span passes
//! through, a [`Scrub`]. Given the host's clock and random bytes, it starts
//! a [`Tracer`], which begins a [`Span`] for each piece of work, keeps it
//! once it ends, and sends what it keeps through any client.
//!
//! ```
//! use lunarlight_http::{Headers, Method, Response};
//! use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock, answered};
//! use lunarlight_trace::{Endpoint, Kind, Scrub, Tracing};
//!
//! /// A redactor that takes the one value this service knows is secret.
//! struct Knowing;
//!
//! impl Scrub for Knowing {
//!     fn text<'t>(&self, text: &'t str) -> std::borrow::Cow<'t, str> {
//!         text.replace("hunter2", "[REDACTED]").into()
//!     }
//!
//!     fn value(&self, value: &mut serde_json::Value) {
//!         if let Some(object) = value.as_object_mut() {
//!             for member in object.values_mut() {
//!                 if let Some(text) = member.as_str() {
//!                     *member = self.text(text).into_owned().into();
//!                 }
//!             }
//!         }
//!     }
//! }
//!
//! const COLLECTOR: &str = "https://collector.example/v1/traces";
//! let tracing = Tracing::new("notes", Endpoint::json(COLLECTOR), Knowing);
//! let clock = StoppedClock::at("2026-12-14T09:00:00Z".parse()?);
//! let tracer = tracing.start(clock, FakeRandom::seeded(7));
//!
//! let mut span = tracer.begin("read the note", Kind::Internal, None).ok_or("no bytes")?;
//! span.set("note.owner", "hunter2");
//! span.end();
//! assert_eq!(tracer.pending(), 1);
//!
//! let took = Response::new(200, Headers::new(), "{}");
//! let collector = ScriptedHttp::default().answering(Method::Post, COLLECTOR, took);
//! assert_eq!(answered(tracer.flush(&collector))??, 1);
//! let sent = String::from_utf8(collector.sent()[0].body.clone())?;
//! assert!(sent.contains(r#""name":"read the note""#));
//! assert!(!sent.contains("hunter2"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What is here
//!
//! - [`SpanContext`]: where a span stands in its trace, read from a
//!   request's `traceparent` and `tracestate` with
//!   [`SpanContext::received`], and carried on to a request it sends with
//!   [`SpanContext::carried_by`], as W3C Trace Context has it; each read on
//!   its own with `http`'s
//!   [`read_traceparent`](lunarlight_http::trace_context::read_traceparent)
//!   and [`TraceState::read`](lunarlight_http::trace_context::TraceState::read), and their
//!   ids a [`TraceId`] and a [`SpanId`]. They are values of `http`'s, which
//!   a message that carries a trace without making one reads too, and a
//!   span names them as its own. [`Carrying`] wraps any client of
//!   `lunarlight_http::Http`, an egress policy's among them, so that every
//!   request it sends carries a span's trace on.
//! - [`Tracing`] and [`Limits`]: what a service traces with, and how much
//!   it keeps, and [`Tracer`], which begins each [`Span`] and keeps it,
//!   once it ends, in a queue of a bounded length: a span that ends while
//!   the queue is full, of records or of bytes, is dropped and counted, as
//!   a request is never slowed for its trace. What was held before it stays.
//! - [`Span`], of a [`Kind`], which says what it is by attributes, each a
//!   [`Value`], and how it went by a [`Status`]. Each text it is told
//!   passes through the redactor as it is told: an attribute as the member
//!   of an object, so that a credential's key takes its value whole, and a
//!   name and the words of a status as text. It is kept as a
//!   [`SpanRecord`], each of whose [`Attribute`]s has passed through one.
//!   What an error said is told by attributes too: each field
//!   `lunarlight_said::Said::fields` answers, its id and its public
//!   arguments, is a [`Value`], for a span and a log record alike.
//! - [`Tracer::take`]: what is held, written as the request that sends it
//!   to the [`Endpoint`], OTLP over HTTP; [`Tracer::settle`], what its
//!   answer says came of it, in [`Counts`]; and [`Tracer::flush`], both
//!   over a client of `lunarlight_http::Http`, an egress policy's among
//!   them. [`Tracer::due`] says when a flush is worth it. What is written
//!   is of one [`Resource`], the service, and one [`Scope`], the library
//!   that wrote it down.
//! - Each [`Endpoint`] says its [`Encoding`]: OTLP over HTTP in JSON, which
//!   [`otlp::json`] writes, or in binary protobuf, which [`otlp::proto`]
//!   writes by a hand-written encoder, each field by the number
//!   `opentelemetry-proto` gives it at [`PROTO_VERSION`]; or OTLP over
//!   gRPC, the same protobuf in a frame [`grpc`] writes, sent through a
//!   client of HTTP/2 such as `lunarlight-trace-grpc`'s. A collector's
//!   answer is read in the encoding it says it is written in.
//! - [`Metering`] and [`Meter`]: what a service counts with a [`Counter`]
//!   and measures with a [`Histogram`], each point told by attributes that
//!   pass through the redactor, at most as many sets of them as the
//!   [`Limits`] allow, past which a point is counted under [`OVERFLOW`].
//!   Its points count as the [`Temporality`] it is given says, chosen and
//!   never assumed: from when it started, or from the last time it was
//!   read. [`Meter::collect`] reads each [`Metric`] as it stands, and
//!   [`Meter::flush`] sends them, as [`Tracer::flush`] sends spans.
//!   [`Meter::prometheus`] writes them as Prometheus' text exposition,
//!   which [`prometheus`] writes, for a process that is scraped.
//! - [`Logging`] and [`Logger`]: what a service writes of its work as a
//!   [`LogRecord`] of a [`Severity`], its body and its attributes through
//!   the redactor, carrying the trace and the span it was written in, so
//!   that a backend shows it beside them. It is kept and sent as a
//!   tracer's spans are.
//!
//! With the `problem` feature, which is off by default, an
//! [`ExportError`], and `http`'s
//! [`TraceparentError`](lunarlight_http::trace_context::TraceparentError) and
//! [`TraceStateError`](lunarlight_http::trace_context::TraceStateError) each
//! explain themselves as a `lunarlight_problem::Problem`.
//!
//! # Sending what is held
//!
//! The crate reaches no runtime, so nothing here sends in its own time:
//! [`Tracer::flush`], or [`Tracer::take`] and [`Tracer::settle`], send by
//! hand, where the host can do work that answers no one. Records that the
//! collector does not take are counted as failed and not sent again, and
//! [`ExportError::may_pass`] says whether to wait before the next.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod attribute;
mod carrying;
mod export;
pub mod grpc;
mod limits;
mod log;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod metric;
pub mod otlp;
#[cfg(feature = "problem")]
mod problem;
pub mod prometheus;
mod queue;
mod span;
#[cfg(test)]
mod tables;
#[cfg(test)]
mod testing;
mod tracer;

pub use attribute::{Attribute, List, Scrub, Value};
pub use carrying::Carrying;
pub use export::{Counts, Encoding, Endpoint, Export, ExportError, JSON, MOST_ANSWER, Signal};
pub use limits::Limits;
pub use log::{LogParts, LogRecord, Logger, Logging, Severity};
pub use metric::{
    Counted, Counter, DEFAULT_BOUNDS, Data, Histogram, HistogramPoint, Meter, Metering, Metric,
    Number, NumberPoint, OVERFLOW, SECONDS_BOUNDS, Temporality,
};
pub use otlp::proto::{PROTO_VERSION, PROTOBUF};
pub use otlp::{Resource, Scope};
pub use span::{Kind, Span, SpanParts, SpanRecord, Status};
pub use tracer::{Tracer, Tracing};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// trace was not read from a request, or a collector did not take what it
/// was sent, into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
// What this crate's own signatures name of W3C Trace Context, which
// `lunarlight-http` holds, handed on so that a caller names it without a
// dependency of its own.
pub use lunarlight_http::trace_context::{SpanContext, SpanId, TraceId};

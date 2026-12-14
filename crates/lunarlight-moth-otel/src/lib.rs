//! Moth's tracing: a span for each request and job, sent over OTLP where the
//! host lets it, each attribute through `redact` first, so that no span
//! carries a credential.
//!
//! A feature crate is a part an application may leave out, so it names
//! `moth` and the components and no other feature crate, builds for both
//! wasm32 targets, and reaches no runtime: a span leaves through the host's
//! egress. The outside crates its row in the architecture table lists are
//! `http`, whose request a span is begun from, and `serde_json`, the value
//! an attribute is handed to the redactor as and a collector's answer is
//! read as.
//!
//! # An application traced
//!
//! [`Tracing`] says how a service traces its work: its name, the collector
//! its spans are sent to, and the redactor every text of a span passes
//! through. Given the host's clock and random bytes, it starts a
//! [`Tracer`], and [`Traced::traced`] hands the tracer to the application,
//! which then begins a span for each request it answers and each job it
//! runs, through the core's `lunarlight_moth::Watch`. A handler takes the
//! [`Trace`] of its request as an argument, to begin a span of its own
//! work and to carry the trace on to a request it sends.
//!
//! ```
//! use std::sync::Arc;
//!
//! use lunarlight_http::{Headers, Method, Response};
//! use lunarlight_moth::{App, Then};
//! use lunarlight_moth_otel::{Endpoint, Kind, Trace, Traced, Tracing};
//! use lunarlight_redact::Redactor;
//! use lunarlight_testkit::{FakeClock, FakeRandom, ScriptedHttp, answered};
//!
//! async fn show(trace: Trace) -> &'static str {
//!     if let Some(mut span) = trace.span("read the note", Kind::Internal) {
//!         span.set("password", "hunter2");
//!         span.end();
//!     }
//!     "a note"
//! }
//!
//! const COLLECTOR: &str = "https://collector.example/v1/traces";
//! let tracing = Tracing::new("notes", Endpoint::new(COLLECTOR), Redactor::builder().build()?);
//! let clock = FakeClock::at("2026-12-14T09:00:00Z".parse()?);
//! let tracer = tracing.start(clock, FakeRandom::seeded(7));
//! let took = Response::new(200, Headers::new(), "{}");
//! let collector = Arc::new(ScriptedHttp::default().answering(Method::Post, COLLECTOR, took));
//! let app = App::new(())
//!     .traced(&tracer, Arc::clone(&collector))
//!     .get("/notes/{id}", show)?;
//!
//! let request = http::Request::get("/notes/7").body(Vec::<u8>::new())?;
//! let response = answered(app.answer(request))?;
//! assert_eq!(response.status(), 200);
//! assert_eq!(tracer.pending(), 2);
//!
//! // What a host that may stop once it is done runs after its answer.
//! let after = app.afterwards(Then::Stops).ok_or("two spans are held")?;
//! answered(after)?;
//! assert_eq!(tracer.counts().sent, 2);
//! let sent = String::from_utf8(collector.sent()[0].body.clone())?;
//! assert!(sent.contains(r#""name":"GET /notes/{id}""#));
//! assert!(!sent.contains("hunter2"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What is here
//!
//! - [`Tracing`] and [`Limits`]: what a service traces with, and how much
//!   it keeps, and [`Tracer`], which begins each [`Span`] and keeps it,
//!   once it ends, in a queue of a bounded length: a span that ends while
//!   the queue is full is dropped and counted, as a request is never
//!   slowed for its trace.
//! - [`Span`], of a [`Kind`], which says what it is by attributes, each a
//!   [`Value`], and how it went by a [`Status`]. Each text it is told
//!   passes through the redactor as it is told: an attribute as the member
//!   of an object, so that a credential's key takes its value whole, and a
//!   name and the words of a status as text.
//! - [`SpanContext`]: where a span stands in its trace, read from a
//!   request's `traceparent` and `tracestate` with
//!   [`SpanContext::received`], and carried on to a request it sends with
//!   [`SpanContext::carried_by`], as W3C Trace Context has it; each read on
//!   its own with [`read_traceparent`] and [`TraceState::read`], and their
//!   ids a [`TraceId`] and a [`SpanId`].
//! - [`Tracer::take`]: what is held, written as the request that sends it
//!   to the [`Endpoint`], OTLP over HTTP in JSON; [`Tracer::settle`], what
//!   its answer says came of it, in [`Counts`]; and [`Tracer::flush`],
//!   both over a client of `lunarlight_http::Http`, an egress policy's
//!   among them. [`Tracer::due`] says when a flush is worth it.
//! - [`Traced`] and [`Trace`]: an application traced, what it holds sent
//!   once it has answered, and the trace a handler takes.
//!
//! With the `problem` feature, on by default, an [`ExportError`], a
//! [`TraceparentError`] and a [`TraceStateError`] each explain themselves
//! as a `lunarlight_problem::Problem`.
//!
//! # Sending what is held
//!
//! The crate reaches no runtime, so nothing here sends a span in its own
//! time: [`Traced::traced`] hands the application, beside the tracer, a
//! `lunarlight_moth::After` that sends what is held through the client it
//! is given, and every host runs that work where it can do work that
//! answers no one. A Worker runs it after its answer, through `waitUntil`;
//! a Compute service and a Spin component after their answer is sent;
//! Lambda between two invocations; and a native process each second, and
//! once more as it stops. Where the host goes on, what is due is sent, one
//! send at a time; where it may stop once it is done, all that is held.
//!
//! Spans that the collector does not take are counted as failed and not
//! sent again. [`Tracer::flush`], or [`Tracer::take`] and
//! [`Tracer::settle`], send by hand, and [`ExportError::may_pass`] says
//! whether to wait before the next.
//!
//! # Not traced
//!
//! A request's path and query, its headers and its body are none of a
//! span's attributes, as each may carry a credential that no rule of the
//! redactor knows by its shape: a token in a path's segment. A handler
//! that wants one says it through a span of its own, through the redactor.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod attribute;
mod context;
mod export;
mod id;
mod moth;
mod otlp;
#[cfg(feature = "problem")]
mod problem;
mod sending;
mod span;
#[cfg(test)]
mod testing;
mod tracer;

pub use attribute::Value;
pub use context::{
    MOST_MEMBERS, SpanContext, TRACEPARENT, TRACESTATE, TraceState, TraceStateError,
    TraceparentError, read_traceparent,
};
pub use export::{Counts, Endpoint, Export, ExportError};
pub use id::{SpanId, TraceId};
pub use moth::{Trace, Traced};
pub use span::{Kind, Span, Status};
pub use tracer::{Limits, Tracer, Tracing};

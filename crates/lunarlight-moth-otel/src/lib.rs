//! Moth's tracing, metrics and logs: a span for each request and job, a
//! measure of how long each request took, and each line of the log as a
//! record in its request's span, sent over OTLP where the host lets it,
//! each attribute through `redact` first, so that no span, point or record
//! carries a credential.
//!
//! A feature crate is a part an application may leave out, so it names
//! `moth` and the components and no other feature crate, builds for both
//! wasm32 targets, and reaches no runtime: a span leaves through the host's
//! egress.
//!
//! What a span, a point, a record and an export are, and Trace Context, are
//! `lunarlight-trace`'s, which any service takes and an application names
//! from there; this crate hands them to Moth's watch, its extractors and
//! its work after an answer.
//!
//! The outside crate its row in the architecture table lists is `http`,
//! whose request a span is begun from.
//!
//! # An application traced
//!
//! [`Tracing`](lunarlight_trace::Tracing) says how a service traces its
//! work: its name, the collector its spans are sent to, and the redactor
//! every text of a span passes through. Given the host's clock and random
//! bytes, it starts a [`Tracer`](lunarlight_trace::Tracer).
//!
//! And [`AppOtel::traced`] hands the tracer to the application, which then
//! begins a span for each request it answers and each job it runs, through
//! the core's `lunarlight_moth::Watch`.
//! Each request's trace begins there, whatever `traceparent` it carries;
//! [`AppOtel::traced_trusting`] carries on those of the networks it names.
//!
//! A handler takes the [`Trace`] of its request as an argument, to begin a
//! span of its own work and to carry the trace on to a request it sends.
//!
//! ```
//! use std::sync::Arc;
//!
//! use lunarlight_http::{Headers, Method, Response};
//! use lunarlight_moth::{App, Then};
//! use lunarlight_moth_otel::{AppOtel, Trace};
//! use lunarlight_redact::Redactor;
//! use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock, answered};
//! use lunarlight_trace::{Endpoint, Kind, Tracing};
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
//! let tracing = Tracing::new("notes", Endpoint::json(COLLECTOR), Redactor::builder().build()?);
//! let clock = StoppedClock::at("2026-12-14T09:00:00Z".parse()?);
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
//! # An application measured
//!
//! [`AppOtel::metered`] hands a `lunarlight_trace`
//! [`Meter`](lunarlight_trace::Meter) to the application, which then measures
//! how long each request took in the histogram `http.server.request.duration`,
//! in seconds, as HTTP's semantic conventions name it, told by its method, its
//! route's template and its status: never by its path, whose values may be a
//! credential.
//!
//! Any host sends [`Meter::flush`](lunarlight_trace::Meter::flush) to a
//! collector, and a Worker writes the points of a meter of delta points to
//! Analytics Engine through `lunarlight-moth-workers`' `Analytics`.
//!
//! [`AppOtel::prometheus`] mounts a `GET` route that answers
//! [`Meter::prometheus`](lunarlight_trace::Meter::prometheus), the meter's text
//! for a Prometheus server to scrape, as `text/plain; version=0.0.4`, which no
//! cache keeps.
//!
//! The text names the application's routes and how much each is asked, so
//! the route is answered only past a guard the application chooses, as
//! doctor's report is, and has no form without one.
//!
//! It is counted from when the meter started whatever its temporality, so a
//! scrape takes nothing an export would send.
//!
//! ```
//! use std::sync::Arc;
//!
//! use http::StatusCode;
//! use lunarlight_moth::{App, Extract, Incoming, TestHost, Wiring};
//! use lunarlight_moth_otel::AppOtel;
//! use lunarlight_redact::Redactor;
//! use lunarlight_testkit::{StoppedClock, answered};
//! use lunarlight_trace::{Metering, Temporality};
//!
//! /// The application's guard: a request on its scraper's network alone.
//! struct Scraper;
//!
//! impl<C> Extract<C> for Scraper {
//!     type Refused = StatusCode;
//!
//!     fn wiring() -> Wiring {
//!         Wiring::nothing()
//!     }
//!
//!     fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
//!         match incoming.headers().get("x-scraper") {
//!             Some(value) if value == "yes" => Ok(Self),
//!             _ => Err(StatusCode::NOT_FOUND),
//!         }
//!     }
//! }
//!
//! let clock = StoppedClock::at("2026-12-14T09:00:00Z".parse()?);
//! let redactor = Redactor::builder().build()?;
//! let meter = Metering::new("notes", redactor, Temporality::Cumulative).start(clock.clone());
//! let app = App::new(())
//!     .metered(&meter, clock)
//!     .get("/notes/{id}", || async { "a note" })?
//!     .prometheus::<Scraper>("/metrics", &meter)?;
//! let host = answered(TestHost::start(app))??;
//!
//! let note = http::Request::get("/notes/7").header("host", "localhost").body(Vec::new())?;
//! answered(host.answer(note))?;
//! let scrape = http::Request::get("/metrics")
//!     .header("host", "localhost")
//!     .header("x-scraper", "yes")
//!     .body(Vec::new())?;
//! let scraped = answered(host.answer(scrape))?;
//! assert_eq!(scraped.status(), 200);
//! assert!(String::from_utf8(scraped.body().clone())?.contains("http_route=\"/notes/{id}\""));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # An application's log sent
//!
//! [`AppOtel::recorded`] hands a `lunarlight_trace::Logger`, which
//! [`Logging`](lunarlight_trace::Logging) starts, to the application as a sink
//! of its log beside those it has. Each line is a record of its text, its
//! level, its fields and its request's id, in the span the request is traced
//! by, so that a backend shows a request's lines beside its spans.
//!
//! No line waits for the collector. One that comes while the logger's queue is
//! full, of 2048 records or of 8 MiB unless its
//! [`Limits`](lunarlight_trace::Limits) say otherwise, is lost, and so are
//! those the collector did not take, each counted in the logger's
//! [`Counts`](lunarlight_trace::Counts): an application that must not lose a
//! line writes it to its host's own log as well.
//!
//! ```
//! use std::sync::Arc;
//!
//! use lunarlight_http::{Headers, Method, Response};
//! use lunarlight_log::field;
//! use lunarlight_moth::{App, Logger, Then};
//! use lunarlight_moth_otel::AppOtel;
//! use lunarlight_redact::Redactor;
//! use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};
//! use lunarlight_trace::{Endpoint, Logging};
//!
//! async fn order(logger: Logger) -> &'static str {
//!     logger.with([field("order.id", "o-17")]).info("an order was placed");
//!     "placed"
//! }
//!
//! const COLLECTOR: &str = "https://collector.example/v1/logs";
//! let clock = StoppedClock::at("2026-12-14T09:00:00Z".parse()?);
//! let redactor = Redactor::builder().build()?;
//! let logger = Logging::new("orders", Endpoint::json(COLLECTOR), redactor).start(clock);
//! let took = Response::new(200, Headers::new(), "{}");
//! let collector = Arc::new(ScriptedHttp::default().answering(Method::Post, COLLECTOR, took));
//! let app = App::new(())
//!     .recorded(&logger, Arc::clone(&collector))
//!     .post("/orders", order)?;
//!
//! answered(app.answer(http::Request::post("/orders").body(Vec::<u8>::new())?))?;
//! answered(app.afterwards(Then::Stops).ok_or("two records are held")?)?;
//! let sent = String::from_utf8(collector.sent()[0].body.clone())?;
//! assert!(sent.contains(r#"{"key":"order.id","value":{"stringValue":"o-17"}}"#));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What is here
//!
//! - [`AppOtel`]: an application traced, measured, its meter answered to a
//!   Prometheus server's scrape, and its log sent as records, what it holds
//!   sent once it has answered.
//! - [`Trace`]: the trace a handler takes.
//! - What they are built of is `lunarlight_trace`'s, named from there:
//!   `Tracing`, `Tracer`, `Span` of a `Kind` and a `Status`, `SpanContext`,
//!   `Endpoint`, `Counts`, `Limits`, `Logging`, `Metering`, `Temporality`
//!   and `Meter`.
//!
//! # Sending what is held
//!
//! The crate reaches no runtime, so nothing here sends a span in its own
//! time: [`AppOtel::traced`] hands the application, beside the tracer, a
//! `lunarlight_moth::After` that sends what is held through the client it
//! is given, and every host runs that work where it can do work that
//! answers no one.
//!
//! A Worker runs it after its answer, through `waitUntil`; a Compute
//! service and a Spin component after their answer is sent; Lambda between
//! two invocations; and a native process each second, and once more as it
//! stops.
//!
//! Where the host goes on, what is due is sent, one send at a time; where
//! it may stop once it is done, all that is held.
//!
//! Spans that the collector does not take are counted as failed and not
//! sent again. `Tracer::flush`, or `Tracer::take` and `Tracer::settle`,
//! send by hand, and `ExportError::may_pass` says whether to wait before
//! the next.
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

mod app;
mod metered;
mod moth;
mod recorded;
mod scraped;
mod sending;
#[cfg(test)]
mod testing;

pub use app::AppOtel;
pub use metered::DURATION;
pub use moth::Trace;

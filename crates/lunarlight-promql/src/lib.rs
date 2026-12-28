//! Layer 2, engines: `PromQL` read and answered, over samples a port hands
//! in.
//!
//! `PromQL` is the language Prometheus is asked questions in, and what a
//! dashboard sends to whatever says it is one. [`Query::parse`] reads a
//! query and checks it whole, before anything is read for it. An [`Engine`]
//! answers it, about one moment or over a range, and [`Api`] takes the
//! parameters of a request to Prometheus' HTTP API and answers in the JSON
//! Prometheus writes.
//!
//! The engine keeps no samples. It asks for them through the [`Samples`]
//! port, once for each selector of a query and with a bound on how many, and
//! works everything out from what it was handed. [`Memory`] is a small,
//! bounded store behind that port, which takes the scrapes
//! `lunarlight-exposition` reads. There is no runtime and no socket here,
//! and the time comes from a `lunarlight_clock::Clock`.
//!
//! # What is answered
//!
//! The whole stable language of Prometheus 3.17, and its answers are held to
//! Prometheus' own test suite: the same extrapolation of `rate`, the same
//! order of additions, the same warnings.
//!
//! - What Prometheus has behind a flag for experiments is refused by its
//!   name: `limitk`, `info`, `fill`, and the functions its documentation
//!   marks.
//! - Native histograms are not read, so a store hands in numbers alone. The
//!   functions of them answer nothing, as Prometheus' do for a number.
//! - Of values that are the same, `topk` keeps those whose series come first
//!   in the order of their labels.
//!
//! # What it may cost
//!
//! A query is a line of text that may ask for a year of every series, so
//! [`Limits`] bounds its length and depth, its steps, series and samples and
//! the time it takes. Each is checked before the work: a query that would
//! need more is refused, not cut short. The time is looked at between two
//! series, two windows and two reads of the store, and a store that hangs is
//! for the caller's own timer to give up on.
//!
//! The limits it starts with are a guess at a small server, and yours may be
//! another. [`Answer::cost`] says what each answer took of them, as does
//! [`Reply::cost`] behind the API: [`Limits::work`] says how to find a limit
//! by it, and [`MemoryLimits::target`] how to find a target's share.
//!
//! No error says what a query or a label holds, and no `Debug` shows a
//! label's value. Whoever serves [`Api`] decides who may ask.
//!
//! With the `problem` feature, which is off by default, each error explains
//! itself as a `lunarlight_problem::Problem`.
//!
//! ```
//! use lunarlight_clock::SystemClock;
//! use lunarlight_promql::{Engine, Labels, Limits, Memory, MemoryLimits, Query, Value};
//!
//! let store = Memory::new(MemoryLimits::new());
//! for (at, value) in [(0, 0.0), (60_000, 30.0), (120_000, 60.0)] {
//!     let labels = Labels::new([("__name__", "requests_total"), ("job", "api")]);
//!     store.record(&labels, at, value)?;
//! }
//!
//! let query = Query::parse("sum by (job) (rate(requests_total[2m]))", Limits::new())?;
//! let engine = Engine::new(store, SystemClock);
//! let answer = engine.instant(&query, 120_000);
//! # let std::task::Poll::Ready(answer) = lunarlight_port::poll_once(answer) else { return Ok(()) };
//! let Value::Vector(series) = answer?.value else {
//!     return Ok(());
//! };
//! assert_eq!(series[0].0.get("job"), "api");
//! assert_eq!(series[0].1.value, 0.5);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]
// A query asks for as many samples as its author likes, and an overflow
// panics in a debug build and wraps in a release one. Every count and every
// moment saturates.
#![deny(clippy::arithmetic_side_effects)]

mod answer;
mod api;
mod ast;
mod buckets;
mod dates;
mod engine;
mod error;
mod evaluate;
mod frame;
mod function;
mod labels;
mod lex;
mod limits;
mod line;
mod matcher;
mod memory;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod meter;
mod notes;
mod parse;
#[cfg(feature = "problem")]
mod problem;
mod samples;
mod sums;
mod template;
mod windows;
mod word;

pub use answer::{Answer, Cost, Value};
pub use api::{Api, Endpoint, Reply};
pub use engine::{Engine, Query};
pub use error::{Error, Kind};
pub use labels::{Labels, NAME};
pub use limits::Limits;
pub use matcher::{Comparison, Matcher};
pub use memory::{Memory, MemoryError, MemoryLimits};
pub use samples::{
    DynSamples, Metadata, STALE, Sample, Samples, SamplesError, Selection, Series, is_stale,
};
pub use word::duration;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// query is not answered or a sample is not kept into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

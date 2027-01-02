//! `trace`: a span's context read and carried on, and the bridge's tracer,
//! meter and logger, each a class holding the bridge's own, with its
//! functions as `trace_<function>`. A configuration, a context and an
//! attribute are JSON, as the bridge's module writes them; the collector's
//! address and each of its headers are handed beside them as bytes, with
//! their names and the hosts each is bound to, and held as the bridge's
//! secret handles from there. The time, `now`, is in whole milliseconds since
//! the Unix epoch, and how long a span lasted in nanoseconds.

use std::time::Duration;

use lunarlight_bridge::Instant;
use lunarlight_bridge::trace as bridge;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::failure::{Result, answered, guarded};
use crate::redact::Redactor;
use crate::secrets::{Bounds, Lent, bound, lent};

/// A secret of an export as it is handed over: its value, its name, and the
/// hosts it is bound to with whether over plain `http` too.
type Exposed = (Vec<u8>, Option<String>, Option<(Vec<String>, bool)>);

/// Adds the classes and functions of `trace` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> Result<()> {
    module.add_class::<TraceEndpoint>()?;
    module.add_class::<Export>()?;
    module.add_class::<Tracer>()?;
    module.add_class::<Span>()?;
    module.add_class::<Meter>()?;
    module.add_class::<Counter>()?;
    module.add_class::<Histogram>()?;
    module.add_class::<Logger>()?;
    module.add("TRACE_MOST_DRAWN", bridge::MOST_DRAWN)?;
    module.add_function(wrap_pyfunction!(trace_traceparent, module)?)?;
    module.add_function(wrap_pyfunction!(trace_tracestate, module)?)?;
    module.add_function(wrap_pyfunction!(trace_received, module)?)?;
    module.add_function(wrap_pyfunction!(trace_carried, module)?)?;
    Ok(())
}

/// The `traceparent` `text`, read, as JSON.
#[pyfunction]
fn trace_traceparent(text: &str) -> Result<String> {
    guarded(|| bridge::traceparent(text))
}

/// The `tracestate` the JSON list `values` says, as JSON.
#[pyfunction]
fn trace_tracestate(values: &str) -> Result<String> {
    guarded(|| bridge::tracestate(values))
}

/// The context a request's JSON `headers` carry on, as JSON, or `null`.
#[pyfunction]
fn trace_received(headers: &str) -> Result<String> {
    guarded(|| bridge::received(headers))
}

/// The headers a request carries the JSON `context` on in, as JSON.
#[pyfunction]
fn trace_carried(context: &str) -> Result<String> {
    guarded(|| bridge::carried(context))
}

/// A collector's address and headers, held as secrets: it shows its
/// encoding and its host alone.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct TraceEndpoint(bridge::Endpoint);

#[pymethods]
impl TraceEndpoint {
    /// The endpoint the JSON `given` writes, each secret it names the bytes
    /// at its place in `values`, under the name at the same place in `names`
    /// and bound as `bounds` says there: to the hosts it lists, over plain
    /// `http` too where the flag beside them is set, or to nothing where it
    /// is `None`.
    #[new]
    fn new(
        given: &str,
        values: Vec<Lent>,
        names: Vec<Option<String>>,
        bounds: Bounds,
    ) -> Result<Self> {
        guarded(|| {
            let secrets = bound(values, names, bounds)?;
            bridge::Endpoint::new(given, &lent(&secrets)).map(Self)
        })
    }

    /// The host its address names.
    fn host(&self) -> Result<String> {
        answered(|| self.0.host().to_owned())
    }

    /// Its encoding and its host.
    fn __repr__(&self) -> Result<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// Records written as the request that sends them.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Export(bridge::Export);

#[pymethods]
impl Export {
    /// What it sends.
    fn signal(&self) -> Result<&'static str> {
        answered(|| self.0.signal())
    }

    /// How many records it sends.
    fn records(&self) -> Result<usize> {
        answered(|| self.0.records())
    }

    /// The host it is sent to.
    fn host(&self) -> Result<String> {
        answered(|| self.0.host().to_owned())
    }

    /// The request, as JSON, each secret named by its place.
    fn request(&self) -> Result<String> {
        answered(|| self.0.request())
    }

    /// Each secret the request names, in order, its value, its name and the
    /// hosts it is bound to, as an endpoint is handed them, for the package
    /// that holds each as its own secret at once.
    fn expose_secrets(&self) -> Result<Vec<Exposed>> {
        answered(|| {
            let secrets = self.0.secrets().iter();
            let exposed = secrets.map(|secret| {
                let value = secret.expose().to_vec();
                (value, secret.name().map(str::to_owned), secret.bound())
            });
            exposed.collect()
        })
    }

    /// The body the request sends.
    fn body<'py>(&self, py: Python<'py>) -> Result<Bound<'py, PyBytes>> {
        let body = answered(|| self.0.body().to_vec())?;
        Ok(PyBytes::new(py, &body))
    }

    /// What and how many it sends, and its host.
    fn __repr__(&self) -> Result<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// What begins spans and keeps them until they are sent.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Tracer(bridge::Tracer);

#[pymethods]
impl Tracer {
    /// The tracer the JSON `described` configures, sending to `endpoint`,
    /// each text through `redactor`.
    #[new]
    fn new(described: &str, endpoint: &TraceEndpoint, redactor: &Redactor) -> Result<Self> {
        guarded(|| bridge::Tracer::new(described, &endpoint.0, redactor.bridge()).map(Self))
    }

    /// A span, begun at `now` as the JSON `begun` says, its ids drawn from
    /// `random`; `None` where `random` holds too few bytes.
    fn begin(&self, begun: &str, random: &[u8], now: i64) -> Result<Option<Span>> {
        guarded(|| {
            let span = self.0.begin(begun, random, Instant::of(now)?)?;
            Ok(span.map(Span))
        })
    }

    /// The context a request's JSON `headers` carry on, as JSON, or `null`.
    fn carried_on(&self, headers: &str) -> Result<String> {
        guarded(|| self.0.carried_on(headers))
    }

    /// What came of every span so far, as JSON.
    fn counts(&self) -> Result<String> {
        answered(|| self.0.counts())
    }

    /// How many spans are held.
    fn pending(&self) -> Result<usize> {
        answered(|| self.0.pending())
    }

    /// Whether what is held is due to be sent at `now`.
    fn due(&self, now: i64) -> Result<bool> {
        guarded(|| Ok(self.0.due(Instant::of(now)?)))
    }

    /// The oldest spans held, written as the request that sends them.
    fn take(&self) -> Result<Option<Export>> {
        answered(|| self.0.take().map(Export))
    }

    /// How many of `records` spans the collector took, by the JSON
    /// `answer` and its `body`.
    fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize> {
        guarded(|| self.0.settle(records, answer, body))
    }

    /// What came of its spans.
    fn __repr__(&self) -> Result<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// One piece of work a tracer began.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Span(bridge::Span);

#[pymethods]
impl Span {
    /// Its context, as JSON.
    fn context(&self) -> Result<String> {
        answered(|| self.0.context())
    }

    /// Whether what it is told is kept.
    fn is_recording(&self) -> Result<bool> {
        answered(|| self.0.is_recording())
    }

    /// Names it `name`.
    fn name(&self, name: &str) -> Result<()> {
        answered(|| self.0.name(name))
    }

    /// Says the JSON `attributes` of it.
    fn set(&self, attributes: &str) -> Result<()> {
        guarded(|| self.0.set(attributes))
    }

    /// Says how it went, the JSON `status`.
    fn status(&self, status: &str) -> Result<()> {
        guarded(|| self.0.status(status))
    }

    /// Ends it `nanoseconds` after it was begun, by the clock it was begun by.
    fn end(&self, nanoseconds: u64) -> Result<()> {
        answered(|| self.0.end(Duration::from_nanos(nanoseconds)))
    }

    /// Its context, and whether it is recording.
    fn __repr__(&self) -> Result<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// What counts and measures a service's work.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Meter(bridge::Meter);

#[pymethods]
impl Meter {
    /// The meter the JSON `described` configures, started at `now`, each
    /// text through `redactor`.
    #[new]
    fn new(described: &str, redactor: &Redactor, now: i64) -> Result<Self> {
        guarded(|| bridge::Meter::new(described, redactor.bridge(), Instant::of(now)?).map(Self))
    }

    /// The counter `name`.
    fn counter(&self, name: &str, description: &str, unit: &str) -> Result<Counter> {
        answered(|| Counter(self.0.counter(name, description, unit)))
    }

    /// The histogram `name`, bounded by the JSON `bounds`, or `null` for
    /// the default bounds.
    fn histogram(
        &self,
        name: &str,
        description: &str,
        unit: &str,
        bounds: &str,
    ) -> Result<Histogram> {
        guarded(|| {
            self.0
                .histogram(name, description, unit, bounds)
                .map(Histogram)
        })
    }

    /// Every metric read at `now`, written as the request that sends it to
    /// `endpoint`.
    fn take(&self, endpoint: &TraceEndpoint, now: i64) -> Result<Option<Export>> {
        guarded(|| Ok(self.0.take(&endpoint.0, Instant::of(now)?).map(Export)))
    }

    /// How many of `records` points the collector took, by the JSON
    /// `answer` and its `body`.
    fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize> {
        guarded(|| self.0.settle(records, answer, body))
    }

    /// What came of every point so far, as JSON.
    fn counts(&self) -> Result<String> {
        answered(|| self.0.counts())
    }

    /// Every metric as Prometheus' text, read at `now`.
    fn prometheus(&self, now: i64) -> Result<String> {
        guarded(|| Ok(self.0.prometheus(Instant::of(now)?)))
    }

    /// Its temporality, its instruments, and what came of what it sent.
    fn __repr__(&self) -> Result<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// A sum that only ever grows.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Counter(bridge::Counter);

#[pymethods]
impl Counter {
    /// Adds `value` to the sum of the JSON `attributes`.
    fn add(&self, value: u64, attributes: &str) -> Result<()> {
        guarded(|| self.0.add(value, attributes))
    }

    /// Its name.
    fn __repr__(&self) -> Result<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// What is measured of each piece of work, in buckets.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Histogram(bridge::Histogram);

#[pymethods]
impl Histogram {
    /// Counts `value` in the buckets of the JSON `attributes`.
    fn record(&self, value: f64, attributes: &str) -> Result<()> {
        guarded(|| self.0.record(value, attributes))
    }

    /// Its name.
    fn __repr__(&self) -> Result<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// What writes a service's log records and keeps them until they are sent.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Logger(bridge::Logger);

#[pymethods]
impl Logger {
    /// The logger the JSON `described` configures, sending to `endpoint`,
    /// each text through `redactor`.
    #[new]
    fn new(described: &str, endpoint: &TraceEndpoint, redactor: &Redactor) -> Result<Self> {
        guarded(|| bridge::Logger::new(described, &endpoint.0, redactor.bridge()).map(Self))
    }

    /// Writes the record the JSON `emitted` says at `now`.
    fn emit(&self, emitted: &str, now: i64) -> Result<()> {
        guarded(|| self.0.emit(emitted, Instant::of(now)?))
    }

    /// What came of every record so far, as JSON.
    fn counts(&self) -> Result<String> {
        answered(|| self.0.counts())
    }

    /// How many records are held.
    fn pending(&self) -> Result<usize> {
        answered(|| self.0.pending())
    }

    /// Whether what is held is due to be sent at `now`.
    fn due(&self, now: i64) -> Result<bool> {
        guarded(|| Ok(self.0.due(Instant::of(now)?)))
    }

    /// The oldest records held, written as the request that sends them.
    fn take(&self) -> Result<Option<Export>> {
        answered(|| self.0.take().map(Export))
    }

    /// How many of `records` records the collector took, by the JSON
    /// `answer` and its `body`.
    fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize> {
        guarded(|| self.0.settle(records, answer, body))
    }

    /// What came of its records.
    fn __repr__(&self) -> Result<String> {
        answered(|| format!("{:?}", self.0))
    }
}

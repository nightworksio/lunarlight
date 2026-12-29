//! `trace`: a span's context read and carried on, and the bridge's tracer,
//! meter and logger, each a class holding the bridge's own, with its
//! functions as `trace_<function>`. A configuration, a context and an
//! attribute are JSON, as the bridge's module writes them; the collector's
//! address and each of its headers are handed beside them as text, with
//! their names and the hosts each is bound to, and held as the bridge's
//! secret handles from there.

use lunarlight_bridge::trace as bridge;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::failure::{answered, guarded};
use crate::redact::Redactor;
use crate::secrets::{Bounds, bound, lent};

/// A secret of an export as it is handed over: its value, its name, and the
/// hosts it is bound to with whether over plain `http` too.
type Exposed = (String, Option<String>, Option<(Vec<String>, bool)>);

/// Adds the classes and functions of `trace` to `module`.
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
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
fn trace_traceparent(text: &str) -> PyResult<String> {
    guarded(|| bridge::traceparent(text))
}

/// The `tracestate` the JSON list `values` says, as JSON.
#[pyfunction]
fn trace_tracestate(values: &str) -> PyResult<String> {
    guarded(|| bridge::tracestate(values))
}

/// The context a request's JSON `headers` carry on, as JSON, or `null`.
#[pyfunction]
fn trace_received(headers: &str) -> PyResult<String> {
    guarded(|| bridge::received(headers))
}

/// The headers a request carries the JSON `context` on in, as JSON.
#[pyfunction]
fn trace_carried(context: &str) -> PyResult<String> {
    guarded(|| bridge::carried(context))
}

/// A collector's address and headers, held as secrets: it shows its
/// encoding and its host alone.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct TraceEndpoint(bridge::Endpoint);

#[pymethods]
impl TraceEndpoint {
    /// The endpoint the JSON `given` writes, each secret it names the text
    /// at its place in `values`, under the name at the same place in `names`
    /// and bound as `bounds` says there: to the hosts it lists, over plain
    /// `http` too where the flag beside them is set, or to nothing where it
    /// is `None`.
    #[new]
    fn new(
        given: &str,
        values: Vec<String>,
        names: Vec<Option<String>>,
        bounds: Bounds,
    ) -> PyResult<Self> {
        guarded(|| {
            let secrets = bound(values, names, bounds)?;
            bridge::Endpoint::new(given, &lent(&secrets)).map(Self)
        })
    }

    /// The host its address names.
    fn host(&self) -> PyResult<String> {
        answered(|| self.0.host().to_owned())
    }

    /// Its encoding and its host.
    fn __repr__(&self) -> PyResult<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// Records written as the request that sends them.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Export(bridge::Export);

#[pymethods]
impl Export {
    /// What it sends.
    fn signal(&self) -> PyResult<&'static str> {
        answered(|| self.0.signal())
    }

    /// How many records it sends.
    fn records(&self) -> PyResult<usize> {
        answered(|| self.0.records())
    }

    /// The host it is sent to.
    fn host(&self) -> PyResult<String> {
        answered(|| self.0.host().to_owned())
    }

    /// The request, as JSON, each secret named by its place.
    fn request(&self) -> PyResult<String> {
        answered(|| self.0.request())
    }

    /// Each secret the request names, in order, its value, its name and the
    /// hosts it is bound to, as an endpoint is handed them, for the package
    /// that holds each as its own secret at once.
    fn expose_secrets(&self) -> PyResult<Vec<Exposed>> {
        answered(|| {
            let secrets = self.0.secrets().iter();
            let exposed = secrets.map(|secret| {
                let value = String::from_utf8_lossy(secret.expose()).into_owned();
                (value, secret.name().map(str::to_owned), secret.bound())
            });
            exposed.collect()
        })
    }

    /// The body the request sends.
    fn body<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let body = answered(|| self.0.body().to_vec())?;
        Ok(PyBytes::new(py, &body))
    }

    /// What and how many it sends, and its host.
    fn __repr__(&self) -> PyResult<String> {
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
    fn new(described: &str, endpoint: &TraceEndpoint, redactor: &Redactor) -> PyResult<Self> {
        guarded(|| bridge::Tracer::new(described, &endpoint.0, redactor.bridge()).map(Self))
    }

    /// A span, begun at `now` as the JSON `begun` says, its ids drawn from
    /// `random`; `None` where `random` holds too few bytes.
    fn begin(&self, begun: &str, random: &[u8], now: f64) -> PyResult<Option<Span>> {
        guarded(|| self.0.begin(begun, random, now).map(|span| span.map(Span)))
    }

    /// The context a request's JSON `headers` carry on, as JSON, or `null`.
    fn carried_on(&self, headers: &str) -> PyResult<String> {
        guarded(|| self.0.carried_on(headers))
    }

    /// What came of every span so far, as JSON.
    fn counts(&self) -> PyResult<String> {
        answered(|| self.0.counts())
    }

    /// How many spans are held.
    fn pending(&self) -> PyResult<usize> {
        answered(|| self.0.pending())
    }

    /// Whether what is held is due to be sent at `now`.
    fn due(&self, now: f64) -> PyResult<bool> {
        answered(|| self.0.due(now))
    }

    /// The oldest spans held, written as the request that sends them.
    fn take(&self) -> PyResult<Option<Export>> {
        answered(|| self.0.take().map(Export))
    }

    /// How many of `records` spans the collector took, by the JSON
    /// `answer` and its `body`.
    fn settle(&self, records: usize, answer: &str, body: &[u8]) -> PyResult<usize> {
        guarded(|| self.0.settle(records, answer, body))
    }

    /// What came of its spans.
    fn __repr__(&self) -> PyResult<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// One piece of work a tracer began.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Span(bridge::Span);

#[pymethods]
impl Span {
    /// Its context, as JSON.
    fn context(&self) -> PyResult<String> {
        answered(|| self.0.context())
    }

    /// Whether what it is told is kept.
    fn is_recording(&self) -> PyResult<bool> {
        answered(|| self.0.is_recording())
    }

    /// Names it `name`.
    fn name(&self, name: &str) -> PyResult<()> {
        answered(|| self.0.name(name))
    }

    /// Says the JSON `attributes` of it.
    fn set(&self, attributes: &str) -> PyResult<()> {
        guarded(|| self.0.set(attributes))
    }

    /// Says how it went, the JSON `status`.
    fn status(&self, status: &str) -> PyResult<()> {
        guarded(|| self.0.status(status))
    }

    /// Ends it at `now`.
    fn end(&self, now: f64) -> PyResult<()> {
        answered(|| self.0.end(now))
    }

    /// Its context, and whether it is recording.
    fn __repr__(&self) -> PyResult<String> {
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
    fn new(described: &str, redactor: &Redactor, now: f64) -> PyResult<Self> {
        guarded(|| bridge::Meter::new(described, redactor.bridge(), now).map(Self))
    }

    /// The counter `name`.
    fn counter(&self, name: &str, description: &str, unit: &str) -> PyResult<Counter> {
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
    ) -> PyResult<Histogram> {
        guarded(|| {
            self.0
                .histogram(name, description, unit, bounds)
                .map(Histogram)
        })
    }

    /// Every metric read at `now`, written as the request that sends it to
    /// `endpoint`.
    fn take(&self, endpoint: &TraceEndpoint, now: f64) -> PyResult<Option<Export>> {
        answered(|| self.0.take(&endpoint.0, now).map(Export))
    }

    /// How many of `records` points the collector took, by the JSON
    /// `answer` and its `body`.
    fn settle(&self, records: usize, answer: &str, body: &[u8]) -> PyResult<usize> {
        guarded(|| self.0.settle(records, answer, body))
    }

    /// What came of every point so far, as JSON.
    fn counts(&self) -> PyResult<String> {
        answered(|| self.0.counts())
    }

    /// Every metric as Prometheus' text, read at `now`.
    fn prometheus(&self, now: f64) -> PyResult<String> {
        answered(|| self.0.prometheus(now))
    }

    /// Its temporality, its instruments, and what came of what it sent.
    fn __repr__(&self) -> PyResult<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// A sum that only ever grows.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Counter(bridge::Counter);

#[pymethods]
impl Counter {
    /// Adds `value` to the sum of the JSON `attributes`.
    fn add(&self, value: u64, attributes: &str) -> PyResult<()> {
        guarded(|| self.0.add(value, attributes))
    }

    /// Its name.
    fn __repr__(&self) -> PyResult<String> {
        answered(|| format!("{:?}", self.0))
    }
}

/// What is measured of each piece of work, in buckets.
#[pyclass(frozen, module = "lunarlight_native._native")]
pub(crate) struct Histogram(bridge::Histogram);

#[pymethods]
impl Histogram {
    /// Counts `value` in the buckets of the JSON `attributes`.
    fn record(&self, value: f64, attributes: &str) -> PyResult<()> {
        guarded(|| self.0.record(value, attributes))
    }

    /// Its name.
    fn __repr__(&self) -> PyResult<String> {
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
    fn new(described: &str, endpoint: &TraceEndpoint, redactor: &Redactor) -> PyResult<Self> {
        guarded(|| bridge::Logger::new(described, &endpoint.0, redactor.bridge()).map(Self))
    }

    /// Writes the record the JSON `emitted` says at `now`.
    fn emit(&self, emitted: &str, now: f64) -> PyResult<()> {
        guarded(|| self.0.emit(emitted, now))
    }

    /// What came of every record so far, as JSON.
    fn counts(&self) -> PyResult<String> {
        answered(|| self.0.counts())
    }

    /// How many records are held.
    fn pending(&self) -> PyResult<usize> {
        answered(|| self.0.pending())
    }

    /// Whether what is held is due to be sent at `now`.
    fn due(&self, now: f64) -> PyResult<bool> {
        answered(|| self.0.due(now))
    }

    /// The oldest records held, written as the request that sends them.
    fn take(&self) -> PyResult<Option<Export>> {
        answered(|| self.0.take().map(Export))
    }

    /// How many of `records` records the collector took, by the JSON
    /// `answer` and its `body`.
    fn settle(&self, records: usize, answer: &str, body: &[u8]) -> PyResult<usize> {
        guarded(|| self.0.settle(records, answer, body))
    }

    /// What came of its records.
    fn __repr__(&self) -> PyResult<String> {
        answered(|| format!("{:?}", self.0))
    }
}

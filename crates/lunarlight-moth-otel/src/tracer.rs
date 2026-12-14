//! What begins spans and keeps them until they are sent: the host's clock
//! and random bytes, the redactor every text passes through, and a queue
//! of a bounded length.

use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_http::{Http, HttpError, Response};
use lunarlight_rand::Random;
use lunarlight_redact::Redactor;

use crate::attribute::{Attribute, Value};
use crate::context::SpanContext;
use crate::export::{Counts, Endpoint, Export, ExportError, settled};
use crate::id::{SpanId, TraceId};
use crate::otlp;
use crate::span::{Kind, Record, Span};

/// The key of the attribute that names the service, which OTLP asks every
/// resource for.
const SERVICE: &str = "service.name";

/// How much a tracer keeps, and how often what it keeps is due to be sent.
///
/// Memory is bounded: a span that ends while the queue is full is dropped
/// and counted, rather than held or waited for, as a request is never
/// slowed for its trace; a span keeps so many attributes and no more; and a
/// text is kept to so many bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    spans: usize,
    batch: usize,
    attributes: usize,
    value: usize,
    wait: Duration,
}

impl Limits {
    /// The limits a tracer has unless it is given its own, those an OTLP
    /// batch exporter has by default: 2048 spans held, 512 of them sent at
    /// once, 128 attributes to a span, and what was held sent once it has
    /// waited five seconds; and a text of at most 4 KiB.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            spans: 2048,
            batch: 512,
            attributes: 128,
            value: 4096,
            wait: Duration::from_secs(5),
        }
    }

    /// The same, holding at most `spans` spans that have ended and are not
    /// sent yet.
    #[must_use]
    pub const fn spans(mut self, spans: usize) -> Self {
        self.spans = spans;
        self
    }

    /// The same, sending at most `batch` spans in one request, and at
    /// least one.
    #[must_use]
    pub const fn batch(mut self, batch: usize) -> Self {
        self.batch = if batch == 0 { 1 } else { batch };
        self
    }

    /// The same, keeping at most `attributes` attributes of a span.
    #[must_use]
    pub const fn attributes(mut self, attributes: usize) -> Self {
        self.attributes = attributes;
        self
    }

    /// The same, keeping at most `value` bytes of a text: an attribute's,
    /// a span's name and the words of its status.
    #[must_use]
    pub const fn value(mut self, value: usize) -> Self {
        self.value = value;
        self
    }

    /// The same, holding a span that has ended at most `wait` before it is
    /// due to be sent.
    #[must_use]
    pub const fn wait(mut self, wait: Duration) -> Self {
        self.wait = wait;
        self
    }

    /// The most spans held.
    #[must_use]
    pub const fn most_spans(self) -> usize {
        self.spans
    }

    /// The most spans sent in one request.
    #[must_use]
    pub const fn most_batch(self) -> usize {
        self.batch
    }

    /// The most attributes a span keeps.
    #[must_use]
    pub const fn most_attributes(self) -> usize {
        self.attributes
    }

    /// The most bytes of a text kept.
    #[must_use]
    pub const fn most_value(self) -> usize {
        self.value
    }

    /// The longest a span that has ended is held before it is due.
    #[must_use]
    pub const fn most_wait(self) -> Duration {
        self.wait
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// How a service traces its work, before it is given the host's clock and
/// random bytes: its name, the collector its spans are sent to, the
/// redactor every text of a span passes through, and how much is kept.
pub struct Tracing {
    service: String,
    endpoint: Endpoint,
    redactor: Redactor,
    resource: Vec<(String, Value)>,
    limits: Limits,
    continuing: bool,
}

impl Tracing {
    /// The tracing of the service `service`, sending its spans to
    /// `endpoint`, each text of them passed through `redactor` first: one
    /// that knows the application's secrets, beside the rules that ship.
    ///
    /// A request's trace is carried on where it arrives with a
    /// `traceparent`, and every limit is [`Limits::new`]'s.
    #[must_use]
    pub fn new(service: &str, endpoint: Endpoint, redactor: Redactor) -> Self {
        Self {
            service: service.to_owned(),
            endpoint,
            redactor,
            resource: Vec::new(),
            limits: Limits::new(),
            continuing: true,
        }
    }

    /// The same, saying `key` of `value` of the service in every request:
    /// its version, where it runs. The value passes through the redactor
    /// as a span's does.
    #[must_use]
    pub fn resource(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.resource.push((key.to_owned(), value.into()));
        self
    }

    /// The same, keeping as much as `limits` say.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The same, beginning a trace of its own for every request, whatever
    /// `traceparent` it arrives with: for a service that trusts none of
    /// its callers to say which trace it is a part of, or whether it is
    /// sampled.
    #[must_use]
    pub const fn restarting(mut self) -> Self {
        self.continuing = false;
        self
    }

    /// The tracer, reading the time each span begins and ends from `clock`
    /// and drawing the ids of traces and spans from `random`: the host's.
    #[must_use]
    pub fn start(
        self,
        clock: impl Clock + Send + 'static,
        random: impl Random + Send + 'static,
    ) -> Tracer {
        let most = self.limits.most_value();
        let service = (SERVICE.to_owned(), Value::Text(self.service));
        let resource = [service]
            .into_iter()
            .chain(self.resource)
            .map(|(key, value)| Attribute::redacted(&self.redactor, key, value, most))
            .collect();
        Tracer(Arc::new(Inner {
            clock: Box::new(clock),
            random: Box::new(random),
            redactor: self.redactor,
            limits: self.limits,
            resource,
            endpoint: self.endpoint,
            continuing: self.continuing,
            batch: Mutex::new(Batch::default()),
        }))
    }
}

/// Its service, its endpoint as it shows itself, its limits and whether it
/// carries a request's trace on; its resource's values are the redactor's
/// to see first.
impl fmt::Debug for Tracing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tracing")
            .field("service", &self.service)
            .field("endpoint", &self.endpoint)
            .field("limits", &self.limits)
            .field("continuing", &self.continuing)
            .finish_non_exhaustive()
    }
}

/// What a tracer holds, shared by each span it begins.
pub(crate) struct Inner {
    clock: Box<dyn Clock + Send>,
    random: Box<dyn Random + Send>,
    pub(crate) redactor: Redactor,
    pub(crate) limits: Limits,
    resource: Vec<Attribute>,
    endpoint: Endpoint,
    pub(crate) continuing: bool,
    batch: Mutex<Batch>,
}

impl Inner {
    /// The time now, in nanoseconds since the Unix epoch: none before it,
    /// which no host's clock reads.
    pub(crate) fn now(&self) -> u64 {
        u64::try_from(self.clock.now().as_nanosecond()).unwrap_or_default()
    }

    /// Keeps `record` to be sent, where there is room for it, and counts it
    /// as dropped where there is none.
    pub(crate) fn ended(&self, record: Record) {
        let mut batch = self.batch();
        if batch.held.len() < self.limits.most_spans() {
            batch.held.push_back(record);
            batch.counts.ended = batch.counts.ended.saturating_add(1);
        } else {
            batch.counts.dropped = batch.counts.dropped.saturating_add(1);
        }
    }

    /// What is held to be sent, and what came of what was.
    fn batch(&self) -> MutexGuard<'_, Batch> {
        self.batch.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The spans that have ended and are not sent yet, oldest first, and what
/// came of every span so far.
#[derive(Default)]
struct Batch {
    held: VecDeque<Record>,
    counts: Counts,
}

/// What begins a service's spans and keeps them, once they end, until they
/// are sent to its collector over OTLP.
///
/// It reaches no runtime and sends nothing on its own. A span is kept in a
/// queue of a bounded length; [`Tracer::take`] writes what is held as the
/// request that sends it, for whoever holds the client, and
/// [`Tracer::settle`] counts what its answer says came of it.
/// [`Tracer::flush`] does both over a client of the `lunarlight_http::Http`
/// port, an egress policy's among them, and [`Tracer::due`] says when that
/// is worth doing: a host or an application calls it after a request, from
/// a timer, or as a Worker's event ends, as its host allows.
///
/// Cloning one is cheap, and shares what it holds.
#[derive(Clone)]
pub struct Tracer(Arc<Inner>);

impl Tracer {
    /// A span named `name`, of `kind`, begun now: a child of `parent`, of
    /// its trace and sampled as it is, or the first span of a trace of its
    /// own, sampled, where there is none. None where the host gave no
    /// random bytes to draw its id from, which is counted.
    #[must_use]
    pub fn begin(&self, name: &str, kind: Kind, parent: Option<&SpanContext>) -> Option<Span> {
        let random = &*self.0.random;
        let drawn = match parent {
            Some(parent) => SpanId::drawn(random).map(|span| {
                SpanContext::new(parent.trace_id(), span, parent.is_sampled())
                    .with_state(parent.state().clone())
            }),
            None => TraceId::drawn(random).and_then(|trace| {
                SpanId::drawn(random).map(|span| SpanContext::new(trace, span, true))
            }),
        };
        let Ok(context) = drawn else {
            let mut batch = self.0.batch();
            batch.counts.undrawn = batch.counts.undrawn.saturating_add(1);
            return None;
        };
        Some(Span::begun(
            Arc::clone(&self.0),
            name,
            kind,
            context,
            parent,
        ))
    }

    /// What came of every span so far.
    #[must_use]
    pub fn counts(&self) -> Counts {
        self.0.batch().counts
    }

    /// How many spans have ended and are held, not sent yet.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.0.batch().held.len()
    }

    /// Whether what is held is due to be sent: a whole batch of it, or a
    /// span that has waited as long as the limits let it.
    #[must_use]
    pub fn due(&self) -> bool {
        let now = self.0.now();
        let limits = self.0.limits;
        let wait = u64::try_from(limits.most_wait().as_nanos()).unwrap_or(u64::MAX);
        let batch = self.0.batch();
        batch.held.len() >= limits.most_batch()
            || batch
                .held
                .front()
                .is_some_and(|oldest| now.saturating_sub(oldest.end) >= wait)
    }

    /// The oldest spans held, a batch of them at most, taken out and
    /// written as the request that sends them to the collector, OTLP over
    /// HTTP in JSON; none where none is held.
    ///
    /// What is taken is the caller's to send, and to hand back to
    /// [`Tracer::settle`] with its answer, so that the tracer counts what
    /// came of it.
    #[must_use]
    pub fn take(&self) -> Option<Export> {
        let records: Vec<Record> = {
            let mut batch = self.0.batch();
            let count = batch.held.len().min(self.0.limits.most_batch());
            batch.held.drain(..count).collect()
        };
        if records.is_empty() {
            return None;
        }
        let body = otlp::encode(&self.0.resource, &records);
        Some(Export::new(records.len(), self.0.endpoint.request(body)))
    }

    /// Counts what `answer` says came of the `spans` spans an export sent,
    /// and gives how many the collector took.
    ///
    /// # Errors
    ///
    /// [`ExportError`], where the collector did not answer, or answered
    /// with a status other than a success; its spans are counted as
    /// failed, and are not sent again.
    pub fn settle(
        &self,
        spans: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, ExportError> {
        let settled = settled(spans, answer);
        let mut batch = self.0.batch();
        batch.counts.settle(spans, &settled);
        settled
    }

    /// Sends what is held, a batch at a time, through `http`, until what
    /// was held as it was called is sent, and gives how many spans the
    /// collector took.
    ///
    /// A send that is dropped before the collector answered, as a host
    /// that stops cuts one, counts its spans as failed, as they are taken
    /// from the queue for good.
    ///
    /// # Errors
    ///
    /// [`ExportError`], as [`Tracer::settle`] says, at the first batch that
    /// failed; what is held after it is left for the next call.
    pub fn flush<'f, H>(
        &'f self,
        http: &'f H,
    ) -> impl Future<Output = Result<usize, ExportError>> + Send + 'f
    where
        H: Http + ?Sized,
    {
        let mut rounds = self.pending().div_ceil(self.0.limits.most_batch());
        async move {
            let mut sent = 0_usize;
            while rounds > 0
                && let Some(export) = self.take()
            {
                rounds = rounds.saturating_sub(1);
                let spans = export.spans();
                let unsettled = Unsettled {
                    tracer: self,
                    spans,
                };
                let answer = http.send(export.into_request()).await;
                unsettled.settled();
                sent = sent.saturating_add(self.settle(spans, &answer)?);
            }
            Ok(sent)
        }
    }

    /// What the tracer shares with each span it begins.
    pub(crate) const fn inner(&self) -> &Arc<Inner> {
        &self.0
    }
}

/// Spans taken from a tracer to be sent, which are counted as failed where
/// the send is dropped before the collector answered: a flush cut short,
/// as a host that stops cuts one, takes them from the queue for good.
struct Unsettled<'t> {
    tracer: &'t Tracer,
    spans: usize,
}

impl Unsettled<'_> {
    /// The send answered, so what came of it is counted by its answer.
    fn settled(mut self) {
        self.spans = 0;
    }
}

impl Drop for Unsettled<'_> {
    fn drop(&mut self) {
        if self.spans > 0 {
            self.tracer.0.batch().counts.cut(self.spans);
        }
    }
}

/// What came of its spans so far, and how many it holds.
impl fmt::Debug for Tracer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tracer")
            .field("counts", &self.counts())
            .field("pending", &self.pending())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;

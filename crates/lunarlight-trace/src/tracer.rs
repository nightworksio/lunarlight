//! What begins spans and keeps them until they are sent: the host's clock
//! and random bytes, the redactor every text passes through, and a queue
//! of a bounded length.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use lunarlight_clock::Clock;
use lunarlight_http::trace_context::{SpanContext, SpanId, TraceId};
use lunarlight_http::{Http, HttpError, Response};
use lunarlight_rand::Random;

use crate::attribute::{Scrub, Value, weight};
use crate::export::{Counts, Encoding, Endpoint, Export, ExportError, Signal};
use crate::limits::Limits;
use crate::otlp::{Described, Resource, Scope, json, proto};
use crate::queue::{ITEM_BYTES, Queue, Queued};
use crate::span::{Kind, Span, SpanRecord, Status};

/// How a service traces its work, before it is given the host's clock and
/// random bytes: its name, the collector its spans are sent to, the
/// redactor every text of a span passes through, and how much is kept.
pub struct Tracing {
    endpoint: Endpoint,
    described: Described,
    continuing: bool,
}

impl Tracing {
    /// The tracing of the service `service`, sending its spans to
    /// `endpoint`, each text of them passed through `scrub` first: a
    /// redactor that knows the application's secrets, beside the rules
    /// that ship.
    ///
    /// A request's trace is carried on where it arrives with a
    /// `traceparent`, every span is written under this crate's [`Scope`],
    /// and every limit is [`Limits::new`]'s.
    #[must_use]
    pub fn new(service: &str, endpoint: Endpoint, scrub: impl Scrub + 'static) -> Self {
        Self {
            endpoint,
            described: Described::new(service, Arc::new(scrub)),
            continuing: true,
        }
    }

    /// The same, saying `key` of `value` of the service in every request:
    /// its version, where it runs. The value passes through the redactor
    /// as a span's does.
    #[must_use]
    pub fn resource(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.described.told(key, value.into());
        self
    }

    /// The same, keeping as much as `limits` say.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.described.limits = limits;
        self
    }

    /// The same, writing every span under `scope`: the library that
    /// begins them, where it is not this crate.
    #[must_use]
    pub fn scope(mut self, scope: Scope) -> Self {
        self.described.scope = scope;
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
        mut self,
        clock: impl Clock + Send + 'static,
        random: impl Random + Send + 'static,
    ) -> Tracer {
        let resource = self.described.resource();
        Tracer(Arc::new(Inner {
            clock: Box::new(clock),
            random: Box::new(random),
            scrub: self.described.scrub,
            limits: self.described.limits,
            continuing: self.continuing,
            queue: Queue::new(
                self.described.limits,
                self.endpoint,
                resource,
                self.described.scope,
            ),
        }))
    }
}

/// Its service, its endpoint as it shows itself, its scope, its limits and
/// whether it carries a request's trace on; its resource's values are the
/// redactor's to see first.
impl fmt::Debug for Tracing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tracing")
            .field("service", &self.described.service)
            .field("endpoint", &self.endpoint)
            .field("scope", &self.described.scope)
            .field("limits", &self.described.limits)
            .field("continuing", &self.continuing)
            .finish_non_exhaustive()
    }
}

/// What a tracer holds, shared by each span it begins.
pub(crate) struct Inner {
    clock: Box<dyn Clock + Send>,
    random: Box<dyn Random + Send>,
    pub(crate) scrub: Arc<dyn Scrub>,
    pub(crate) limits: Limits,
    continuing: bool,
    queue: Queue<SpanRecord>,
}

impl Inner {
    /// The time now, in nanoseconds since the Unix epoch: none before it,
    /// which no host's clock reads.
    pub(crate) fn now(&self) -> u64 {
        nanos(&*self.clock)
    }

    /// Keeps `record` to be sent, where there is room for it, and counts it
    /// as dropped where there is none.
    pub(crate) fn ended(&self, record: SpanRecord) {
        self.queue.kept(record);
    }
}

/// The time `clock` reads now, in nanoseconds since the Unix epoch: none
/// before it, which no host's clock reads.
pub(crate) fn nanos(clock: &(impl Clock + ?Sized)) -> u64 {
    u64::try_from(clock.now().as_nanosecond()).unwrap_or_default()
}

/// A span is sent as OTLP sends traces.
impl Queued for SpanRecord {
    const SIGNAL: Signal = Signal::Traces;

    fn ended_at(&self) -> u64 {
        self.end
    }

    fn weight(&self) -> usize {
        let words = match &self.status {
            Status::Error(words) => words.as_str(),
            Status::Unset | Status::Ok => "",
        };
        let state = self.context.state().members().map(|(key, value)| {
            ITEM_BYTES
                .saturating_add(key.len())
                .saturating_add(value.len())
        });
        weight([self.name.as_str(), words], &self.attributes).saturating_add(state.sum())
    }

    fn written(
        endpoint: &Endpoint,
        resource: &Resource,
        scope: &Scope,
        records: &[Self],
    ) -> Vec<u8> {
        match endpoint.encoding() {
            Encoding::Json => json::traces(resource, scope, records).into_bytes(),
            _ => proto::traces(resource, scope, records),
        }
    }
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
            self.0.queue.undrawn();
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

    /// The context of the trace a request carries on, which a span of its
    /// work is begun as a child of: what its `headers` say, as
    /// [`SpanContext::received`] reads them, where the tracer carries a
    /// request's trace on, and none where it is
    /// [restarting](Tracing::restarting) every trace.
    #[must_use]
    pub fn carried_on<N, V>(&self, headers: impl IntoIterator<Item = (N, V)>) -> Option<SpanContext>
    where
        N: AsRef<str>,
        V: AsRef<[u8]>,
    {
        if self.0.continuing {
            SpanContext::received(headers)
        } else {
            None
        }
    }

    /// What came of every span so far.
    #[must_use]
    pub fn counts(&self) -> Counts {
        self.0.queue.counts()
    }

    /// How many spans have ended and are held, not sent yet.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.0.queue.pending()
    }

    /// Whether what is held is due to be sent: a whole batch of it, one that
    /// takes half of the bytes that may be held, or a span that has waited as
    /// long as the limits let it.
    #[must_use]
    pub fn due(&self) -> bool {
        self.0.queue.due(self.0.now())
    }

    /// The oldest spans held, a batch of them at most, taken out and
    /// written as the request that sends them to the collector, OTLP over
    /// HTTP in the encoding its endpoint takes; none where none is held.
    ///
    /// What is taken is the caller's to send, and to hand back to
    /// [`Tracer::settle`] with its answer, so that the tracer counts what
    /// came of it.
    #[must_use]
    pub fn take(&self) -> Option<Export> {
        self.0.queue.take()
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
        self.0.queue.settle(spans, answer)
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
        self.0.queue.flush(http)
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

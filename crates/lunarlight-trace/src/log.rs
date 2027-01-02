//! Log records that carry the trace and the span they were written in, so
//! that a collector puts a request's lines beside its spans; each body and
//! each attribute through a redactor, and kept in a queue of a bounded
//! length until it is sent.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use lunarlight_clock::Clock;
use lunarlight_http::trace_context::{SpanContext, SpanId, TraceId};
use lunarlight_http::{Http, HttpError, Response};

use crate::attribute::{Attribute, Scrub, Value, scrubbed_all, scrubbed_text, weight};
use crate::export::{Counts, Encoding, Endpoint, Export, ExportError, Signal};
use crate::limits::Limits;
use crate::otlp::{Described, Resource, Scope, json, proto};
use crate::queue::{Queue, Queued};
use crate::tracer::nanos;

/// How severe what a record says is, as OpenTelemetry's six ranges name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Severity {
    /// What only someone following the code step by step reads.
    Trace,
    /// What someone finding a fault reads.
    Debug,
    /// What happened, as it should.
    Info,
    /// What may be a fault, and was got past.
    Warn,
    /// A fault: something did not happen as it should.
    Error,
    /// A fault the service cannot go on past.
    Fatal,
}

impl Severity {
    /// Every severity, from the least to the most.
    pub const ALL: [Self; 6] = [
        Self::Trace,
        Self::Debug,
        Self::Info,
        Self::Warn,
        Self::Error,
        Self::Fatal,
    ];

    /// The number OTLP writes it as: the first of its range.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Trace => 1,
            Self::Debug => 5,
            Self::Info => 9,
            Self::Warn => 13,
            Self::Error => 17,
            Self::Fatal => 21,
        }
    }

    /// Its word, as OpenTelemetry writes a severity's text: `TRACE`,
    /// `DEBUG`, `INFO`, `WARN`, `ERROR` or `FATAL`.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
            Self::Fatal => "FATAL",
        }
    }

    /// Its word, in `snake_case`, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Fatal => "fatal",
        }
    }
}

/// A log record as it is kept until it is sent: every text in it passed
/// through the redactor.
#[derive(Clone)]
pub struct LogRecord {
    time: u64,
    severity: Severity,
    body: String,
    attributes: Vec<Attribute>,
    dropped: u32,
    trace: Option<(TraceId, SpanId, u8)>,
}

/// What a log record is told, before it passes through a redactor: what
/// [`LogRecord::of`] keeps.
#[derive(Clone)]
#[non_exhaustive]
pub struct LogParts {
    /// When it was written, in nanoseconds since the Unix epoch.
    pub time: u64,
    /// How severe what it says is.
    pub severity: Severity,
    /// What it says.
    pub body: String,
    /// What it says beside, each key once, its last value kept.
    pub attributes: Vec<(String, Value)>,
    /// The span it was written in, where it was written in one.
    pub context: Option<SpanContext>,
}

impl LogRecord {
    /// The record `parts` tell, its body and each attribute passed through
    /// `scrub` and kept to as much as `limits` say.
    #[must_use]
    pub fn of(scrub: &(impl Scrub + ?Sized), limits: Limits, parts: LogParts) -> Self {
        let most = limits.most_value();
        let (attributes, dropped) =
            scrubbed_all(scrub, parts.attributes, limits.most_attributes(), most);
        Self {
            time: parts.time,
            severity: parts.severity,
            body: scrubbed_text(scrub, &parts.body, most),
            attributes,
            dropped,
            trace: parts
                .context
                .map(|context| (context.trace_id(), context.span_id(), context.flags())),
        }
    }

    /// When it was written, in nanoseconds since the Unix epoch.
    #[must_use]
    pub const fn time(&self) -> u64 {
        self.time
    }

    /// How severe what it says is.
    #[must_use]
    pub const fn severity(&self) -> Severity {
        self.severity
    }

    /// What it says, as the redactor left it.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// What it says beside, as the redactor left it.
    #[must_use]
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// How many attributes were told past the most a record keeps.
    #[must_use]
    pub const fn dropped(&self) -> u32 {
        self.dropped
    }

    /// The trace it was written in, where it was written in a span.
    #[must_use]
    pub fn trace_id(&self) -> Option<TraceId> {
        self.trace.map(|(trace, _, _)| trace)
    }

    /// The span it was written in, where it was written in one.
    #[must_use]
    pub fn span_id(&self) -> Option<SpanId> {
        self.trace.map(|(_, span, _)| span)
    }

    /// The flags of the trace it was written in, which say whether the
    /// trace is sampled; none where it was written in no span.
    #[must_use]
    pub fn flags(&self) -> u8 {
        self.trace.map_or(0, |(_, _, flags)| flags)
    }
}

/// Its severity and the trace it was written in: what it says is the
/// collector's to see.
impl fmt::Debug for LogRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LogRecord")
            .field("severity", &self.severity)
            .field("trace", &self.trace_id())
            .field("span", &self.span_id())
            .finish_non_exhaustive()
    }
}

/// A record is sent as OTLP sends logs.
impl Queued for LogRecord {
    const SIGNAL: Signal = Signal::Logs;

    fn ended_at(&self) -> u64 {
        self.time
    }

    fn weight(&self) -> usize {
        weight([self.body.as_str()], &self.attributes)
    }

    fn written(
        endpoint: &Endpoint,
        resource: &Resource,
        scope: &Scope,
        records: &[Self],
    ) -> Vec<u8> {
        match endpoint.encoding() {
            Encoding::Json => json::logs(resource, scope, records).into_bytes(),
            _ => proto::logs(resource, scope, records),
        }
    }
}

/// How a service logs, before it is given the host's clock: its name, the
/// collector its records are sent to, the redactor every text of a record
/// passes through, and how much is kept.
pub struct Logging {
    endpoint: Endpoint,
    described: Described,
}

impl Logging {
    /// The logging of the service `service`, sending its records to
    /// `endpoint`, each text of them passed through `scrub` first: a
    /// redactor that knows the application's secrets, beside the rules
    /// that ship.
    ///
    /// Every record is written under this crate's [`Scope`], and every
    /// limit is [`Limits::new`]'s.
    #[must_use]
    pub fn new(service: &str, endpoint: Endpoint, scrub: impl Scrub + 'static) -> Self {
        Self {
            endpoint,
            described: Described::new(service, Arc::new(scrub)),
        }
    }

    /// The same, saying `key` of `value` of the service in every request:
    /// its version, where it runs. The value passes through the redactor
    /// as a record's does.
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

    /// The same, writing every record under `scope`: the library that
    /// writes them, where it is not this crate.
    #[must_use]
    pub fn scope(mut self, scope: Scope) -> Self {
        self.described.scope = scope;
        self
    }

    /// The logger, reading the time each record is written at from
    /// `clock`: the host's.
    #[must_use]
    pub fn start(mut self, clock: impl Clock + Send + 'static) -> Logger {
        let resource = self.described.resource();
        Logger(Arc::new(LoggerInner {
            clock: Box::new(clock),
            scrub: self.described.scrub,
            limits: self.described.limits,
            queue: Queue::new(
                self.described.limits,
                self.endpoint,
                resource,
                self.described.scope,
            ),
        }))
    }
}

/// Its service, its endpoint as it shows itself, its scope and its limits;
/// its resource's values are the redactor's to see first.
impl fmt::Debug for Logging {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Logging")
            .field("service", &self.described.service)
            .field("endpoint", &self.endpoint)
            .field("scope", &self.described.scope)
            .field("limits", &self.described.limits)
            .finish_non_exhaustive()
    }
}

/// What a logger holds.
struct LoggerInner {
    clock: Box<dyn Clock + Send>,
    scrub: Arc<dyn Scrub>,
    limits: Limits,
    queue: Queue<LogRecord>,
}

/// What writes a service's log records and keeps them until they are sent
/// to its collector over OTLP.
///
/// It reaches no runtime and sends nothing on its own, as a [`Tracer`]
/// does not: [`Logger::flush`] sends what is held through any client.
/// Cloning one is cheap, and shares what it holds.
///
/// [`Tracer`]: crate::Tracer
#[derive(Clone)]
pub struct Logger(Arc<LoggerInner>);

impl Logger {
    /// Writes `body`, of `severity`, saying `attributes` beside it, in the
    /// span `context` stands for where there is one, so that the record
    /// carries its trace and its span: each text passed through the
    /// redactor, and the record kept to be sent where the logger has room
    /// for it and counted as dropped where it has none.
    pub fn emit<K, V>(
        &self,
        severity: Severity,
        body: &str,
        attributes: impl IntoIterator<Item = (K, V)>,
        context: Option<&SpanContext>,
    ) where
        K: Into<String>,
        V: Into<Value>,
    {
        let inner = &*self.0;
        let parts = LogParts {
            time: nanos(&*inner.clock),
            severity,
            body: body.to_owned(),
            attributes: attributes
                .into_iter()
                .map(|(key, value)| (key.into(), value.into()))
                .collect(),
            context: context.cloned(),
        };
        inner
            .queue
            .kept(LogRecord::of(&inner.scrub, inner.limits, parts));
    }

    /// What came of every record so far.
    #[must_use]
    pub fn counts(&self) -> Counts {
        self.0.queue.counts()
    }

    /// How many records are held, not sent yet.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.0.queue.pending()
    }

    /// Whether what is held is due to be sent: a whole batch of it, one that
    /// takes half of the bytes that may be held, or a record that has waited as
    /// long as the limits let it.
    #[must_use]
    pub fn due(&self) -> bool {
        self.0.queue.due(nanos(&*self.0.clock))
    }

    /// The oldest records held, a batch of them at most, taken out and
    /// written as the request that sends them to the collector; none where
    /// none is held. What is taken is the caller's to send, and to hand
    /// back to [`Logger::settle`] with its answer.
    #[must_use]
    pub fn take(&self) -> Option<Export> {
        self.0.queue.take()
    }

    /// Counts what `answer` says came of the `records` records an export
    /// sent, and gives how many the collector took.
    ///
    /// # Errors
    ///
    /// [`ExportError`], where the collector did not answer, or answered
    /// with a status other than a success; its records are counted as
    /// failed, and are not sent again.
    pub fn settle(
        &self,
        records: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, ExportError> {
        self.0.queue.settle(records, answer)
    }

    /// Sends what is held, a batch at a time, through `http`, until what
    /// was held as it was called is sent, and gives how many records the
    /// collector took; a send cut before the collector answered counts its
    /// records as failed.
    ///
    /// # Errors
    ///
    /// [`ExportError`], as [`Logger::settle`] says, at the first batch that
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

/// What came of its records so far, and how many it holds.
impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Logger")
            .field("counts", &self.counts())
            .field("pending", &self.pending())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;

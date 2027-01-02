//! A span: one piece of work of a trace, begun, told what it is, and ended,
//! and the record it is kept as until it is sent.

use std::fmt;
use std::sync::Arc;

use lunarlight_http::trace_context::{SpanContext, SpanId};

use crate::attribute::{Attribute, Scrub, Value, scrubbed_all, scrubbed_text, set};
use crate::limits::Limits;
use crate::tracer::Inner;

/// What a span is to the work around it, as OTLP names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// Work within the service, which no other service waits for: a job.
    Internal,
    /// A request the service answers.
    Server,
    /// A request the service sends and waits for the answer to.
    Client,
    /// A message the service sends and does not wait on.
    Producer,
    /// A message the service takes and handles.
    Consumer,
}

impl Kind {
    /// Every kind, in the order OTLP numbers them.
    pub const ALL: [Self; 5] = [
        Self::Internal,
        Self::Server,
        Self::Client,
        Self::Producer,
        Self::Consumer,
    ];

    /// The number OTLP writes it as.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Internal => 1,
            Self::Server => 2,
            Self::Client => 3,
            Self::Producer => 4,
            Self::Consumer => 5,
        }
    }

    /// Its word, in `snake_case`, the same in every language: the name
    /// OTLP gives it, without its `SPAN_KIND_`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Internal => "internal",
            Self::Server => "server",
            Self::Client => "client",
            Self::Producer => "producer",
            Self::Consumer => "consumer",
        }
    }
}

/// How a span's work went, as OTLP says it.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Status {
    /// Nothing is said of it: the work went as work of its kind goes.
    Unset,
    /// Whoever made the span says the work went well, whatever else did.
    Ok,
    /// The work failed, for the reason written, which is passed through the
    /// redactor as the span keeps it.
    Error(String),
}

impl Status {
    /// The same status, its words passed through `scrub` and kept to `most`
    /// bytes.
    fn scrubbed(self, scrub: &(impl Scrub + ?Sized), most: usize) -> Self {
        match self {
            Self::Error(words) => Self::Error(scrubbed_text(scrub, &words, most)),
            other => other,
        }
    }

    /// The number OTLP writes it as.
    #[must_use]
    pub const fn number(&self) -> u8 {
        match self {
            Self::Unset => 0,
            Self::Ok => 1,
            Self::Error(_) => 2,
        }
    }
}

/// Its kind alone: an error's words may be what a redactor has not seen
/// yet.
impl fmt::Debug for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unset => "Unset",
            Self::Ok => "Ok",
            Self::Error(_) => "Error",
        })
    }
}

/// A span as it is kept once it has ended, until it is sent: every text in
/// it passed through the redactor.
///
/// A [`Span`] that ends is kept as one, and [`SpanRecord::of`] makes one of
/// work that was timed elsewhere, through a redactor alike.
#[derive(Clone)]
pub struct SpanRecord {
    pub(crate) name: String,
    pub(crate) kind: Kind,
    pub(crate) context: SpanContext,
    /// Its parent's span, and whether that is another service's.
    pub(crate) parent: Option<(SpanId, bool)>,
    /// When it began and ended, in nanoseconds since the Unix epoch.
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) attributes: Vec<Attribute>,
    /// How many attributes were set past the most a span keeps.
    pub(crate) dropped: u32,
    pub(crate) status: Status,
}

/// What a span is told, before it passes through a redactor: what
/// [`SpanRecord::of`] keeps.
#[derive(Clone)]
#[non_exhaustive]
pub struct SpanParts {
    /// What it is named.
    pub name: String,
    /// What it is to the work around it.
    pub kind: Kind,
    /// Where it stands in its trace.
    pub context: SpanContext,
    /// The span it is a child of, where it has one.
    pub parent: Option<SpanContext>,
    /// When it began, in nanoseconds since the Unix epoch.
    pub start: u64,
    /// When it ended, in nanoseconds since the Unix epoch.
    pub end: u64,
    /// What it says of itself, each key once, its last value kept.
    pub attributes: Vec<(String, Value)>,
    /// How its work went.
    pub status: Status,
}

impl SpanRecord {
    /// The span `parts` tell, each text of it passed through `scrub` and
    /// kept to as much as `limits` say, as a span that ends is kept.
    #[must_use]
    pub fn of(scrub: &(impl Scrub + ?Sized), limits: Limits, parts: SpanParts) -> Self {
        let most = limits.most_value();
        let (attributes, dropped) =
            scrubbed_all(scrub, parts.attributes, limits.most_attributes(), most);
        Self {
            name: scrubbed_text(scrub, &parts.name, most),
            kind: parts.kind,
            context: parts.context,
            parent: parts
                .parent
                .map(|parent| (parent.span_id(), parent.is_remote())),
            start: parts.start,
            end: parts.end,
            attributes,
            dropped,
            status: parts.status.scrubbed(scrub, most),
        }
    }

    /// What it is named.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it is to the work around it.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// Where it stands in its trace.
    #[must_use]
    pub const fn context(&self) -> &SpanContext {
        &self.context
    }

    /// Its parent's span, where it has one.
    #[must_use]
    pub fn parent(&self) -> Option<SpanId> {
        self.parent.map(|(span, _)| span)
    }

    /// Whether its parent is another service's, read from a request.
    #[must_use]
    pub fn parent_is_remote(&self) -> bool {
        self.parent.is_some_and(|(_, remote)| remote)
    }

    /// When it began, in nanoseconds since the Unix epoch.
    #[must_use]
    pub const fn start(&self) -> u64 {
        self.start
    }

    /// When it ended, in nanoseconds since the Unix epoch.
    #[must_use]
    pub const fn end(&self) -> u64 {
        self.end
    }

    /// What it says of itself, as the redactor left it.
    #[must_use]
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// How many attributes were set past the most a span keeps.
    #[must_use]
    pub const fn dropped(&self) -> u32 {
        self.dropped
    }

    /// How its work went.
    #[must_use]
    pub const fn status(&self) -> &Status {
        &self.status
    }
}

/// Its name's length, its kind and its context: what it says is the
/// collector's to see.
impl fmt::Debug for SpanRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpanRecord")
            .field("kind", &self.kind)
            .field("context", &self.context)
            .field("attributes", &self.attributes)
            .finish_non_exhaustive()
    }
}

/// A span begun: one piece of work of a trace, which says what it is as it
/// goes, and is kept to be sent once it [ends](Span::end).
///
/// A span of a trace that is not sampled is begun all the same, so that
/// the requests it sends on carry its context, and keeps nothing. Every
/// text it is told passes through the tracer's redactor as it is told, so
/// that what it keeps can leave the process; a span that is dropped before
/// it ends is not kept.
pub struct Span {
    inner: Arc<Inner>,
    context: SpanContext,
    record: Option<SpanRecord>,
}

impl Span {
    /// The span `name` of `kind`, at `context`, a child of `parent` where it
    /// has one, begun now.
    pub(crate) fn begun(
        inner: Arc<Inner>,
        name: &str,
        kind: Kind,
        context: SpanContext,
        parent: Option<&SpanContext>,
    ) -> Self {
        let record = context.is_sampled().then(|| SpanRecord {
            name: scrubbed_text(&inner.scrub, name, inner.limits.most_value()),
            kind,
            context: context.clone(),
            parent: parent.map(|parent| (parent.span_id(), parent.is_remote())),
            start: inner.now(),
            end: 0,
            attributes: Vec::new(),
            dropped: 0,
            status: Status::Unset,
        });
        Self {
            inner,
            context,
            record,
        }
    }

    /// Where it stands in its trace: what a request it sends on carries,
    /// and what a span of its own work is begun under.
    #[must_use]
    pub const fn context(&self) -> &SpanContext {
        &self.context
    }

    /// Whether it keeps what it is told: whether its trace is sampled.
    #[must_use]
    pub const fn is_recording(&self) -> bool {
        self.record.is_some()
    }

    /// Names it `name`, in place of the name it was begun with.
    pub fn name(&mut self, name: &str) {
        if let Some(record) = &mut self.record {
            record.name = scrubbed_text(&self.inner.scrub, name, self.inner.limits.most_value());
        }
    }

    /// Sets the attribute `key` to `value`, in place of the value it held,
    /// passed through the redactor first. One set past the most a span
    /// keeps is counted, and not kept.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<Value>) {
        let Some(record) = &mut self.record else {
            return;
        };
        let limits = self.inner.limits;
        let attribute = Attribute::scrubbed(&self.inner.scrub, key, value, limits.most_value());
        set(
            &mut record.attributes,
            &mut record.dropped,
            attribute,
            limits.most_attributes(),
        );
    }

    /// Says how its work went. A status of [`Status::Ok`] is final, as OTLP
    /// has it: it is set by whoever knows best, and nothing said after it
    /// changes it. [`Status::Unset`] changes nothing.
    pub fn status(&mut self, status: Status) {
        let Some(record) = &mut self.record else {
            return;
        };
        let next = match (&record.status, status) {
            (Status::Ok, _) | (_, Status::Unset) => None,
            (_, error @ Status::Error(_)) => {
                Some(error.scrubbed(&self.inner.scrub, self.inner.limits.most_value()))
            }
            (_, ok) => Some(ok),
        };
        if let Some(next) = next {
            record.status = next;
        }
    }

    /// Ends it now, and keeps it to be sent, where its trace is sampled and
    /// the tracer has room for it; where it has none, it is counted as
    /// dropped.
    pub fn end(self) {
        if let Some(mut record) = self.record {
            record.end = self.inner.now();
            self.inner.ended(record);
        }
    }
}

/// Its context, and whether it keeps what it is told: its attributes are
/// the tracer's to send.
impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Span")
            .field("context", &self.context)
            .field("recording", &self.is_recording())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;

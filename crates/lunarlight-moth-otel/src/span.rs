//! A span: one piece of work of a trace, begun, told what it is, and ended.

use std::fmt;
use std::sync::Arc;

use crate::attribute::{Attribute, Value, redacted_text};
use crate::context::SpanContext;
use crate::id::SpanId;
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
#[derive(Clone)]
pub(crate) struct Record {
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
    record: Option<Record>,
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
        let record = context.is_sampled().then(|| Record {
            name: redacted_text(&inner.redactor, name, inner.limits.most_value()),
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
            record.name = redacted_text(&self.inner.redactor, name, self.inner.limits.most_value());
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
        let attribute = Attribute::redacted(
            &self.inner.redactor,
            key.into(),
            value.into(),
            limits.most_value(),
        );
        let room = record.attributes.len() < limits.most_attributes();
        let held = record
            .attributes
            .iter_mut()
            .find(|held| held.key == attribute.key);
        match held {
            Some(held) => *held = attribute,
            None if room => record.attributes.push(attribute),
            None => record.dropped = record.dropped.saturating_add(1),
        }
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
            (_, Status::Error(words)) => Some(Status::Error(redacted_text(
                &self.inner.redactor,
                &words,
                self.inner.limits.most_value(),
            ))),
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

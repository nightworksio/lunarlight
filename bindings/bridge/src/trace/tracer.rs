//! A tracer and the spans it begins.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_trace::{Kind, SpanContext, Status};
use serde::Deserialize;

use super::{Described, Drawn, Endpoint, Export, Handed, Host, Telling, context, counted, shown};
use crate::failure::{Failure, read, written};
use crate::instant::Instant;
use crate::redact::Redactor;

/// What begins spans and keeps them until the host sends them. It shows
/// what came of its spans so far, and how many it holds.
pub struct Tracer {
    engine: lunarlight_trace::Tracer,
    host: Arc<Host>,
    sent_to: String,
}

impl Tracer {
    /// The tracer `described` configures, as the module's doc writes it,
    /// sending its spans to `endpoint`, each text through `redactor`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `described` is not JSON of
    /// that shape.
    pub fn new(described: &str, endpoint: &Endpoint, redactor: &Redactor) -> Result<Self, Failure> {
        let mut described = Described::read(described, "tracer")?;
        let mut tracing = lunarlight_trace::Tracing::new(
            &described.service,
            endpoint.endpoint.clone(),
            redactor.engine().clone(),
        );
        for (key, value) in described.resource()? {
            tracing = tracing.resource(&key, value);
        }
        tracing = tracing.limits(described.limits()).scope(described.scope());
        if described.restarting {
            tracing = tracing.restarting();
        }
        let host = Arc::new(Host::default());
        let tracer = tracing.start(Telling(Arc::clone(&host)), Drawn(Arc::clone(&host)));
        let sent_to = endpoint.host().to_owned();
        Ok(Self {
            engine: tracer,
            host,
            sent_to,
        })
    }

    /// A span, begun at `now` as `begun` says, as JSON:
    ///
    /// ```text
    /// { "name": "GET /notes", "kind": "server", "parent": { "traceparent": … } }
    /// ```
    ///
    /// its kind `internal`, `server`, `client`, `producer` or `consumer`,
    /// and its parent a context as the module's doc writes it, or `null`
    /// for the first span of a trace of its own. Its ids are drawn from
    /// `random`. None where `random` holds too few bytes, which is counted.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `begun` is not JSON of that
    /// shape, or of the kind its parent's `traceparent` or `tracestate` is
    /// refused for.
    pub fn begin(&self, begun: &str, random: &[u8], now: Instant) -> Result<Option<Span>, Failure> {
        let begun: Begun = read(begun)?;
        let kind = Kind::ALL
            .into_iter()
            .find(|kind| kind.name() == begun.kind)
            .ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    "the kind is none of internal, server, client, producer and consumer",
                )
            })?;
        let parent = begun.parent.map(context).transpose()?;
        let span = self.host.at(now.timestamp(), || {
            *self.host.drawn() = random.to_vec();
            let span = self.engine.begin(&begun.name, kind, parent.as_ref());
            self.host.drawn().clear();
            span
        });
        Ok(span.map(|span| Span {
            context: span.context().clone(),
            begun: now,
            held: Mutex::new(Some(span)),
            host: Arc::clone(&self.host),
        }))
    }

    /// The context of the trace a request carries on, its `headers`
    /// `[[name, value], …]` as JSON: as the module's doc writes it, or
    /// `null` where it carries none, or the tracer is restarting every
    /// trace.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `headers` is not JSON of that
    /// shape.
    pub fn carried_on(&self, headers: &str) -> Result<String, Failure> {
        let headers: Vec<(String, String)> = read(headers)?;
        Ok(written(
            &self.engine.carried_on(headers).as_ref().map(shown),
        ))
    }

    /// What came of every span so far, as JSON: `{ "ended", "dropped",
    /// "undrawn", "sent", "rejected", "failed" }`.
    #[must_use]
    pub fn counts(&self) -> String {
        counted(self.engine.counts())
    }

    /// How many spans have ended and are held, not sent yet.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.engine.pending()
    }

    /// Whether what is held is due to be sent at `now`.
    #[must_use]
    pub fn due(&self, now: Instant) -> bool {
        self.host.at(now.timestamp(), || self.engine.due())
    }

    /// The oldest spans held, a batch of them, written as the request that
    /// sends them; none where none is held.
    #[must_use]
    pub fn take(&self) -> Option<Export> {
        super::take(&self.engine, &self.sent_to)
    }

    /// Counts what the collector answered of the `records` spans an export
    /// sent, `answer` and `body` as the module's doc writes them, and gives
    /// how many it took.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of the export's kind, `unanswered`, `refused` or
    /// `failed`, where the collector did not take them, or of kind
    /// `request` where `answer` is not JSON of its shape.
    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        super::settle(&self.engine, records, answer, body)
    }
}

/// What came of its spans, and how many it holds.
impl fmt::Debug for Tracer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.engine, f)
    }
}

/// A span, as a host begins one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Begun {
    name: String,
    kind: String,
    parent: Option<Handed>,
}

/// One piece of work a tracer began. What it is told is kept once it
/// ends; nothing is told it after. It shows its context and whether it is
/// recording, and nothing it was told.
pub struct Span {
    context: SpanContext,
    begun: Instant,
    held: Mutex<Option<lunarlight_trace::Span>>,
    host: Arc<Host>,
}

impl Span {
    /// Its context, as the module's doc writes it.
    #[must_use]
    pub fn context(&self) -> String {
        written(&shown(&self.context))
    }

    /// Whether what it is told is kept: it has not ended, and its trace is
    /// sampled.
    #[must_use]
    pub fn is_recording(&self) -> bool {
        self.with(|span| span.is_recording()).unwrap_or(false)
    }

    /// Names it `name`, in place of the name it was begun with.
    pub fn name(&self, name: &str) {
        self.with(|span| span.name(name));
    }

    /// Says each of `attributes`, a JSON list as the module's doc writes
    /// them, of it.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `attributes` is not JSON of
    /// that shape.
    pub fn set(&self, attributes: &str) -> Result<(), Failure> {
        let attributes = super::attributes(attributes)?;
        self.with(|span| {
            for (key, value) in attributes {
                span.set(key, value);
            }
        });
        Ok(())
    }

    /// Says how it went, `status` as JSON: `"unset"`, `"ok"` or
    /// `{ "error": "words" }`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `status` is none of those.
    pub fn status(&self, status: &str) -> Result<(), Failure> {
        let status = match read(status)? {
            Stated::Code(code) if code == "unset" => Status::Unset,
            Stated::Code(code) if code == "ok" => Status::Ok,
            Stated::Error { error } => Status::Error(error),
            Stated::Code(_) => {
                return Err(Failure::new(
                    Failure::REQUEST,
                    "a status is unset, ok or { error }",
                ));
            }
        };
        self.with(|span| span.status(status));
        Ok(())
    }

    /// Ends it `lasted` after it was begun, keeping it to be sent where its
    /// trace is sampled. It is ended once: what is told it after is not kept.
    ///
    /// A host measures how long by the clock it began it by, so that a span
    /// shorter than a millisecond, which an instant cannot tell, lasts as long
    /// as it did.
    pub fn end(&self, lasted: Duration) {
        let ended = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(span) = ended {
            let ended = self.begun.timestamp().checked_add(lasted);
            self.host.at(ended.unwrap_or(Timestamp::MAX), || span.end());
        }
    }

    /// What `work` answers of the span, where it has not ended.
    fn with<T>(&self, work: impl FnOnce(&mut lunarlight_trace::Span) -> T) -> Option<T> {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
            .map(work)
    }
}

/// Its context, and whether it is recording.
impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Span")
            .field("context", &self.context)
            .field("recording", &self.is_recording())
            .finish_non_exhaustive()
    }
}

/// A status, as a host writes one.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Stated {
    Code(String),
    Error { error: String },
}

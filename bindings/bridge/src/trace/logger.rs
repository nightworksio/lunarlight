//! A logger.

use std::fmt;
use std::sync::Arc;

use lunarlight_trace::{Severity, Value};
use serde::Deserialize;

use super::{Attribute, Described, Endpoint, Export, Handed, Host, Telling, context, counted};
use crate::failure::{Failure, read};
use crate::instant::Instant;
use crate::redact::Redactor;

/// What writes a service's log records and keeps them until the host sends
/// them. It shows what came of its records so far, and how many it holds.
pub struct Logger {
    engine: lunarlight_trace::Logger,
    host: Arc<Host>,
    sent_to: String,
}

/// A record, as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Emitted {
    severity: String,
    body: String,
    #[serde(default)]
    attributes: Vec<Attribute>,
    context: Option<Handed>,
}

impl Logger {
    /// The logger `described` configures, as the module's doc writes it,
    /// sending its records to `endpoint`, each text through `redactor`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `described` is not JSON of
    /// that shape.
    pub fn new(described: &str, endpoint: &Endpoint, redactor: &Redactor) -> Result<Self, Failure> {
        let mut described = Described::read(described, "logger")?;
        let mut logging = lunarlight_trace::Logging::new(
            &described.service,
            endpoint.endpoint.clone(),
            redactor.engine().clone(),
        );
        for (key, value) in described.resource()? {
            logging = logging.resource(&key, value);
        }
        let logging = logging.limits(described.limits()).scope(described.scope());
        let host = Arc::new(Host::default());
        let logger = logging.start(Telling(Arc::clone(&host)));
        let sent_to = endpoint.host().to_owned();
        Ok(Self {
            engine: logger,
            host,
            sent_to,
        })
    }

    /// Writes the record `emitted` says at `now`, as JSON:
    ///
    /// ```text
    /// { "severity": "warn", "body": "…", "attributes": [], "context": { "traceparent": … } }
    /// ```
    ///
    /// its severity `trace`, `debug`, `info`, `warn`, `error` or `fatal`,
    /// and its context that of the span it was written in, where it was.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `emitted` is not JSON of that
    /// shape, or of the kind its context's `traceparent` or `tracestate` is
    /// refused for.
    pub fn emit(&self, emitted: &str, now: Instant) -> Result<(), Failure> {
        let emitted: Emitted = read(emitted)?;
        let severity = Severity::ALL
            .into_iter()
            .find(|severity| severity.name() == emitted.severity)
            .ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    "the severity is none of trace, debug, info, warn, error and fatal",
                )
            })?;
        let attributes: Vec<(String, Value)> = emitted
            .attributes
            .into_iter()
            .map(Attribute::told)
            .collect::<Result<_, _>>()?;
        let context = emitted.context.map(context).transpose()?;
        self.host.at(now.timestamp(), || {
            self.engine
                .emit(severity, &emitted.body, attributes, context.as_ref());
        });
        Ok(())
    }

    /// What came of every record so far, as [`Tracer::counts`](super::Tracer::counts) writes it.
    #[must_use]
    pub fn counts(&self) -> String {
        counted(self.engine.counts())
    }

    /// How many records are held, not sent yet.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.engine.pending()
    }

    /// Whether what is held is due to be sent at `now`.
    #[must_use]
    pub fn due(&self, now: Instant) -> bool {
        self.host.at(now.timestamp(), || self.engine.due())
    }

    /// The oldest records held, a batch of them, written as the request
    /// that sends them; none where none is held.
    #[must_use]
    pub fn take(&self) -> Option<Export> {
        super::take(&self.engine, &self.sent_to)
    }

    /// Counts what the collector answered of the `records` records an
    /// export sent, as [`Tracer::settle`](super::Tracer::settle) does.
    ///
    /// # Errors
    ///
    /// As [`Tracer::settle`](super::Tracer::settle).
    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        super::settle(&self.engine, records, answer, body)
    }
}

/// What came of its records, and how many it holds.
impl fmt::Debug for Logger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.engine, f)
    }
}

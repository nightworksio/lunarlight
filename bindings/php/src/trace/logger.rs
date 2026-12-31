//! A logger.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::trace as bridge;
use serde_json::{Value, json};

use super::export::{Answer, Endpoint, Export, Queued, Settles, flush, settle};
use super::{Limits, Scope, SpanContext, attributes, called, counts, described, now};
use crate::redact::Redactor;

/// What writes a service's log records and keeps them until they are sent
/// to its collector.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Logger")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Logger {
    engine: bridge::Logger,
    batch: usize,
}

#[php_impl]
impl Logger {
    /// The logger of `service`, whose records are sent to `endpoint`, each
    /// text through `redactor`: the resource saying `resource` of the
    /// service, kept to `limits` and written under `scope`.
    ///
    /// # Errors
    ///
    /// A `TypeError` for an attribute that is no string, int, float or bool.
    pub fn __construct(
        service: &str,
        endpoint: &Endpoint,
        redactor: &Redactor,
        resource: Option<&ZendHashTable>,
        limits: Option<&Limits>,
        scope: Option<&Scope>,
    ) -> Result<Self, PhpException> {
        let described = described(service, resource, limits, scope)?;
        let described = Value::Object(described).to_string();
        let engine = bridge::Logger::new(&described, &endpoint.engine, redactor.bridge());
        let engine = called(engine)?;
        Ok(Self {
            engine,
            batch: limits.map_or(512, |limits| usize::try_from(limits.batch).unwrap_or(1)),
        })
    }

    /// Writes `body`, of `severity`, `trace`, `debug`, `info`, `warn`,
    /// `error` or `fatal`, at the time `clock` tells, saying `attributes`
    /// beside it, in the span `context` stands for where there is one: each
    /// text through the redactor.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a severity there is not, a `TypeError` for an
    /// attribute that is no string, int, float or bool or a clock of
    /// another type, and what the clock throws.
    pub fn emit(
        &self,
        severity: &str,
        body: &str,
        attributes: Option<&ZendHashTable>,
        context: Option<&SpanContext>,
        clock: Option<&Zval>,
    ) -> Result<(), PhpException> {
        let emitted = json!({
            "severity": severity,
            "body": body,
            "attributes": self::attributes(attributes)?,
            "context": context.map(SpanContext::handed),
        });
        let at = now(clock)?;
        called(self.engine.emit(&emitted.to_string(), at))
    }

    /// What came of every record so far.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn counts(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        counts(&self.engine.counts())
    }

    /// How many records are held, not sent yet.
    pub fn pending(&self) -> usize {
        self.engine.pending()
    }

    /// Whether what is held is due to be sent at the time `clock` tells.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what it throws.
    pub fn due(&self, clock: Option<&Zval>) -> Result<bool, PhpException> {
        Ok(self.engine.due(now(clock)?))
    }

    /// The oldest records held, a batch of them, written as the request
    /// that sends them; `null` where none is held.
    ///
    /// # Errors
    ///
    /// An `Error` where the request cannot be read, which the bridge never
    /// writes.
    pub fn take(&self) -> Result<Option<Export>, PhpException> {
        self.engine.take().map(Export::of).transpose()
    }

    /// Counts what `answer` says came of `export`, and answers how many
    /// records the collector took.
    ///
    /// # Errors
    ///
    /// An `ExportError` where the collector did not take them.
    pub fn settle(&self, export: &Export, answer: &Answer) -> Result<usize, PhpException> {
        settle(self, export, answer)
    }

    /// Sends what is held through `send`, a batch at a time, and answers how
    /// many records the collector took.
    ///
    /// # Errors
    ///
    /// As `Tracer::flush()`.
    pub fn flush(&self, send: &Zval) -> Result<usize, PhpException> {
        flush(self, self.batch, send)
    }

    /// What a dump shows of it: what came of its records.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        self.counts()
    }
}

impl Queued for Logger {
    fn waiting(&self) -> usize {
        self.engine.pending()
    }

    fn taken(&self) -> Result<Option<Export>, PhpException> {
        self.take()
    }
}

impl Settles for Logger {
    fn settled(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Box<Failure>> {
        self.engine.settle(records, answer, body).map_err(Box::new)
    }
}

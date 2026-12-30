//! A logger.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_trace::Severity;

use super::export::{Answer, Endpoint, Export, Queued, flush, settle, settles_through_engine};
use super::{Limits, Scope, SpanContext, attributes, counts, described};
use crate::redact::Redactor;
use crate::time::{self, Told};
use crate::{failure, number};

/// What writes a service's log records and keeps them until they are sent
/// to its collector.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Logger")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Logger {
    engine: lunarlight_trace::Logger,
    /// The moment PHP's clock told before the call that reads it.
    told: Told,
    /// The host what it takes is sent to.
    sent_to: String,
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
        let described = described(resource, limits, scope)?;
        let mut logging = lunarlight_trace::Logging::new(
            service,
            endpoint.engine().clone(),
            redactor.engine().clone(),
        );
        for (key, value) in described.resource {
            logging = logging.resource(&key, value);
        }
        let logging = logging.limits(described.limits).scope(described.scope);
        let told = Told::default();
        Ok(Self {
            engine: logging.start(told.clone()),
            told,
            sent_to: endpoint.host().to_owned(),
            batch: described.limits.most_batch(),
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
        let attributes = self::attributes(attributes)?;
        let at = time::told(clock)?;
        let severity = Severity::ALL
            .into_iter()
            .find(|each| each.name() == severity)
            .ok_or_else(|| {
                failure::value_error(
                    "the severity is none of trace, debug, info, warn, error and fatal",
                )
            })?;
        self.told.set(at);
        let context = context.map(SpanContext::engine);
        self.engine.emit(severity, body, attributes, context);
        Ok(())
    }

    /// What came of every record so far.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn counts(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        counts(self.engine.counts())
    }

    /// How many records are held, not sent yet.
    pub fn pending(&self) -> i64 {
        number::whole(self.engine.pending())
    }

    /// Whether what is held is due to be sent at the time `clock` tells.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what it throws.
    pub fn due(&self, clock: Option<&Zval>) -> Result<bool, PhpException> {
        self.told.set(time::told(clock)?);
        Ok(self.engine.due())
    }

    /// The oldest records held, a batch of them, written as the request
    /// that sends them; `null` where none is held.
    pub fn take(&self) -> Option<Export> {
        let taken = self.engine.take();
        taken.map(|export| Export::of(export, &self.sent_to))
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

    fn taken(&self) -> Option<Export> {
        self.take()
    }
}

settles_through_engine!(Logger);

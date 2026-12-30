//! A tracer and the spans it begins.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_trace::{Kind, Status};

use super::export::{Answer, Endpoint, Export, Queued, flush, settle, settles_through_engine};
use super::{Drawn, Limits, Scope, SpanContext, counts, described, drawn};
use crate::redact::Redactor;
use crate::time::{self, Told};
use crate::{failure, number};

/// The kind of a span begun without one: work inside the service.
const INTERNAL: &str = "internal";

/// The most random bytes a span draws: a trace's id, 16 of them, and its
/// own, 8.
const MOST_DRAWN: i64 = 24;

/// What begins spans and keeps them until they are sent to the collector.
/// It sends nothing on its own: `flush()` sends what is held through a
/// callable.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Tracer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Tracer {
    engine: lunarlight_trace::Tracer,
    /// The moment PHP's clock told before the call that reads it.
    told: Told,
    /// The bytes PHP drew for the span being begun.
    drawn: Drawn,
    /// The host what it takes is sent to.
    sent_to: String,
    batch: usize,
}

#[php_impl]
impl Tracer {
    /// The attribute of the resource that names the service.
    const SERVICE: &str = "service.name";

    /// The scope everything is written under, unless another is given.
    const SCOPE: &str = "lunarlight-trace";

    /// The tracer of `service`, whose spans are sent to `endpoint`, each
    /// text through `redactor`: the resource saying `resource` of the
    /// service, kept to `limits`, written under `scope`, and, `restarting`,
    /// beginning a trace of its own for every request.
    ///
    /// # Errors
    ///
    /// A `TypeError` for an attribute of the resource that is no string, int,
    /// float or bool.
    #[php(defaults(restarting = false))]
    pub fn __construct(
        service: &str,
        endpoint: &Endpoint,
        redactor: &Redactor,
        resource: Option<&ZendHashTable>,
        limits: Option<&Limits>,
        scope: Option<&Scope>,
        restarting: bool,
    ) -> Result<Self, PhpException> {
        let described = described(resource, limits, scope)?;
        let mut tracing = lunarlight_trace::Tracing::new(
            service,
            endpoint.engine().clone(),
            redactor.engine().clone(),
        );
        for (key, value) in described.resource {
            tracing = tracing.resource(&key, value);
        }
        tracing = tracing.limits(described.limits).scope(described.scope);
        if restarting {
            tracing = tracing.restarting();
        }
        let (told, drawn) = (Told::default(), Drawn::default());
        Ok(Self {
            engine: tracing.start(told.clone(), drawn.clone()),
            told,
            drawn,
            sent_to: endpoint.host().to_owned(),
            batch: described.limits.most_batch(),
        })
    }

    /// A span named `name`, of `kind`, `internal`, `server`, `client`,
    /// `producer` or `consumer`, begun at the time `clock` tells: a child of
    /// `parent`, or the first span of a trace of its own. Its ids are drawn
    /// from `random`, PHP's own where it is left out. `null` where the
    /// randomizer gave too few bytes, which is counted.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a kind there is not, a `TypeError` for a clock or
    /// a randomizer of another type, and what either throws, as it is.
    #[php(defaults(kind = INTERNAL))]
    pub fn begin(
        &self,
        name: &str,
        kind: &str,
        parent: Option<&SpanContext>,
        random: Option<&Zval>,
        clock: Option<&Zval>,
    ) -> Result<Option<Span>, PhpException> {
        let drawn = draw(random)?;
        let at = time::told(clock)?;
        let kind = Kind::ALL
            .into_iter()
            .find(|each| each.name() == kind)
            .ok_or_else(|| {
                failure::value_error(
                    "the kind is none of internal, server, client, producer and consumer",
                )
            })?;
        self.told.set(at);
        *self.drawn.held() = drawn;
        let span = self
            .engine
            .begin(name, kind, parent.map(SpanContext::engine));
        Ok(span.map(|span| Span {
            context: span.context().clone(),
            held: Some(span),
            told: self.told.clone(),
        }))
    }

    /// The context of the trace a request carries on, its headers as
    /// `SpanContext::received()` takes them; `null` where it carries none,
    /// or the tracer begins a trace of its own for every request.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a header that is no name and string.
    pub fn carried_on(&self, headers: &ZendHashTable) -> Result<Option<SpanContext>, PhpException> {
        let headers = super::headers(headers)?;
        Ok(self.engine.carried_on(headers).map(SpanContext::of))
    }

    /// What came of every span so far: `ended`, `dropped`, `undrawn`,
    /// `sent`, `rejected` and `failed`.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn counts(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        counts(self.engine.counts())
    }

    /// How many spans have ended and are held, not sent yet.
    pub fn pending(&self) -> i64 {
        number::whole(self.engine.pending())
    }

    /// Whether what is held is due to be sent at the time `clock` tells: a
    /// whole batch, half of the bytes that may be held, or a span that has
    /// waited as long as the limits let it.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what it throws.
    pub fn due(&self, clock: Option<&Zval>) -> Result<bool, PhpException> {
        self.told.set(time::told(clock)?);
        Ok(self.engine.due())
    }

    /// The oldest spans held, a batch of them, written as the request that
    /// sends them; `null` where none is held.
    pub fn take(&self) -> Option<Export> {
        let taken = self.engine.take();
        taken.map(|export| Export::of(export, &self.sent_to))
    }

    /// Counts what `answer` says came of `export`, and answers how many
    /// spans the collector took.
    ///
    /// # Errors
    ///
    /// An `ExportError` where the collector did not take them.
    pub fn settle(&self, export: &Export, answer: &Answer) -> Result<usize, PhpException> {
        settle(self, export, answer)
    }

    /// Sends what is held through `send`, which takes an `Export` and
    /// answers an `Answer`, a batch at a time, until what was held as it
    /// was called is sent, and answers how many spans the collector took.
    ///
    /// # Errors
    ///
    /// An `ExportError` at the first batch that failed, what is held after
    /// it left for the next call; and what `send` throws, as it is, once
    /// what it was handed is counted as failed.
    pub fn flush(&self, send: &Zval) -> Result<usize, PhpException> {
        flush(self, self.batch, send)
    }

    /// What a dump shows of it: what came of its spans.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        self.counts()
    }
}

impl Queued for Tracer {
    fn waiting(&self) -> usize {
        self.engine.pending()
    }

    fn taken(&self) -> Option<Export> {
        self.take()
    }
}

settles_through_engine!(Tracer);

/// The random bytes a span's ids are drawn from, by `random`, a
/// `Random\Randomizer`, or PHP's own `random_bytes()`. A randomizer that
/// throws gives none, and the span is not begun.
///
/// # Errors
///
/// A `TypeError` for a randomizer of another type.
fn draw(random: Option<&Zval>) -> Result<Vec<u8>, PhpException> {
    let most = MOST_DRAWN;
    let Some(random) = random.filter(|random| !random.is_null()) else {
        return failure::call("random_bytes", vec![&most]).and_then(|bytes| drawn(&bytes));
    };
    let bytes = failure::randomizer(random)?.try_call_method("getBytes", vec![&most])?;
    drawn(&bytes)
}

/// One piece of work a tracer began. What it is told is kept once it ends;
/// nothing is told it after. It shows nothing it was told.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Span")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Span {
    context: lunarlight_trace::SpanContext,
    /// The crate's span, none once it ended.
    held: Option<lunarlight_trace::Span>,
    /// The clock of the tracer that began it.
    told: Told,
}

#[php_impl]
impl Span {
    /// Where it stands in its trace.
    pub fn context(&self) -> SpanContext {
        SpanContext::of(self.context.clone())
    }

    /// Whether what it is told is kept: it has not ended, and its trace is
    /// sampled.
    pub fn is_recording(&self) -> bool {
        self.held
            .as_ref()
            .is_some_and(lunarlight_trace::Span::is_recording)
    }

    /// Names it `name`, in place of the name it was begun with.
    pub fn name(&mut self, name: &str) {
        if let Some(span) = &mut self.held {
            span.name(name);
        }
    }

    /// Says `value` of it under `key`, through the redactor.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a value that is no string, int, float or bool, and
    /// no list of one of these.
    pub fn set(&mut self, key: &str, value: &Zval) -> Result<(), PhpException> {
        let value = super::attribute(value)?;
        if let Some(span) = &mut self.held {
            span.set(key, value);
        }
        Ok(())
    }

    /// Says each of `attributes`, `[$key => $value, …]`, of it, through the
    /// redactor.
    ///
    /// # Errors
    ///
    /// As `set()`.
    pub fn set_all(&mut self, attributes: &ZendHashTable) -> Result<(), PhpException> {
        let attributes = super::attributes(Some(attributes))?;
        if let Some(span) = &mut self.held {
            for (key, value) in attributes {
                span.set(key, value);
            }
        }
        Ok(())
    }

    /// Says how it went: `unset`, `ok`, or `error`, for the reason `words`
    /// give, which pass through the redactor.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a code there is not.
    pub fn status(&mut self, code: &str, words: Option<&str>) -> Result<(), PhpException> {
        let status = match code {
            "unset" => Status::Unset,
            "ok" => Status::Ok,
            "error" => Status::Error(words.unwrap_or_default().to_owned()),
            _ => return Err(failure::value_error("a status is unset, ok or { error }")),
        };
        if let Some(span) = &mut self.held {
            span.status(status);
        }
        Ok(())
    }

    /// Ends it at the time `clock` tells, keeping it to be sent where its
    /// trace is sampled.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what it throws.
    pub fn end(&mut self, clock: Option<&Zval>) -> Result<(), PhpException> {
        let at = time::told(clock)?;
        if let Some(span) = self.held.take() {
            self.told.set(at);
            span.end();
        }
        Ok(())
    }

    /// What a dump shows of it: its context's ids.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        super::shown(&[
            ("traceId", self.context.trace_id().to_string()),
            ("spanId", self.context.span_id().to_string()),
            ("recording", self.is_recording().to_string()),
        ])
    }
}

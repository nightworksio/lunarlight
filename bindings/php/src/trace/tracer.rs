//! A tracer and the spans it begins.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use ext_php_rs::zend::ClassEntry;
use lunarlight_bridge::Failure;
use lunarlight_bridge::trace as bridge;
use serde_json::{Value, json};

use super::export::{Answer, Endpoint, Export, Queued, Settles, flush, settle};
use super::{Limits, Scope, SpanContext, called, context, counts, described, drawn, now};
use crate::failure;
use crate::redact::Redactor;

/// The kind of a span begun without one: work inside the service.
const INTERNAL: &str = "internal";

/// What begins spans and keeps them until they are sent to the collector.
/// It sends nothing on its own: `flush()` sends what is held through a
/// callable.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Tracer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Tracer {
    engine: bridge::Tracer,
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
    ) -> PhpResult<Self> {
        let mut described = described(service, resource, limits, scope)?;
        described.insert("restarting".to_owned(), json!(restarting));
        let described = Value::Object(described).to_string();
        let engine = called(bridge::Tracer::new(
            &described,
            &endpoint.engine,
            redactor.bridge(),
        ))?;
        Ok(Self {
            engine,
            batch: limits.map_or(512, |limits| usize::try_from(limits.batch).unwrap_or(1)),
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
    ) -> PhpResult<Option<Span>> {
        let begun =
            json!({ "name": name, "kind": kind, "parent": parent.map(SpanContext::handed) });
        let drawn = draw(random)?;
        let at = now(clock)?;
        let span = called(self.engine.begin(&begun.to_string(), &drawn, at))?;
        Ok(span.map(Span))
    }

    /// The context of the trace a request carries on, its headers as
    /// `SpanContext::received()` takes them; `null` where it carries none,
    /// or the tracer begins a trace of its own for every request.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a header that is no name and string.
    pub fn carried_on(&self, headers: &ZendHashTable) -> PhpResult<Option<SpanContext>> {
        context(&called(self.engine.carried_on(&super::headers(headers)?))?)
    }

    /// What came of every span so far: `ended`, `dropped`, `undrawn`,
    /// `sent`, `rejected` and `failed`.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn counts(&self) -> PhpResult<ZBox<ZendHashTable>> {
        counts(&self.engine.counts())
    }

    /// How many spans have ended and are held, not sent yet.
    pub fn pending(&self) -> usize {
        self.engine.pending()
    }

    /// Whether what is held is due to be sent at the time `clock` tells: a
    /// whole batch, or a span that has waited as long as the limits let it.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what it throws.
    pub fn due(&self, clock: Option<&Zval>) -> PhpResult<bool> {
        Ok(self.engine.due(now(clock)?))
    }

    /// The oldest spans held, a batch of them, written as the request that
    /// sends them; `null` where none is held.
    ///
    /// # Errors
    ///
    /// An `Error` where the request cannot be read, which the bridge never
    /// writes.
    pub fn take(&self) -> PhpResult<Option<Export>> {
        self.engine.take().map(Export::of).transpose()
    }

    /// Counts what `answer` says came of `export`, and answers how many
    /// spans the collector took.
    ///
    /// # Errors
    ///
    /// An `ExportError` where the collector did not take them.
    pub fn settle(&self, export: &Export, answer: &Answer) -> PhpResult<usize> {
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
    pub fn flush(&self, send: &Zval) -> PhpResult<usize> {
        flush(self, self.batch, send)
    }

    /// What a dump shows of it: what came of its spans.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        self.counts()
    }
}

impl Queued for Tracer {
    fn waiting(&self) -> usize {
        self.engine.pending()
    }

    fn taken(&self) -> PhpResult<Option<Export>> {
        self.take()
    }
}

impl Settles for Tracer {
    fn settled(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        self.engine.settle(records, answer, body)
    }
}

/// The random bytes a span's ids are drawn from, by `random`, a
/// `Random\Randomizer`, or PHP's own `random_bytes()`. A randomizer that
/// throws gives none, and the span is not begun.
///
/// # Errors
///
/// A `TypeError` for a randomizer of another type.
fn draw(random: Option<&Zval>) -> PhpResult<Vec<u8>> {
    let most = i64::try_from(bridge::MOST_DRAWN).unwrap_or(24);
    let Some(random) = random.filter(|random| !random.is_null()) else {
        return failure::call("random_bytes", vec![&most]).and_then(|bytes| drawn(&bytes));
    };
    let randomizer = random
        .object()
        .filter(|random| {
            ClassEntry::try_find("Random\\Randomizer")
                .is_some_and(|entry| random.instance_of(entry))
        })
        .ok_or_else(|| failure::type_error("a Random\\Randomizer was expected"))?;
    let bytes = randomizer.try_call_method("getBytes", vec![&most])?;
    drawn(&bytes)
}

/// One piece of work a tracer began. What it is told is kept once it ends;
/// nothing is told it after. It shows nothing it was told.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Span")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Span(bridge::Span);

#[php_impl]
impl Span {
    /// Where it stands in its trace.
    ///
    /// # Errors
    ///
    /// An `Error` where the context cannot be read, which the bridge never
    /// writes.
    pub fn context(&self) -> PhpResult<SpanContext> {
        // Made before it is known to be needed, as a span always has its
        // context, and a closure for it would be code no span runs.
        let none = failure::failed("the span", "it has no context");
        context(&self.0.context())?.ok_or(none)
    }

    /// Whether what it is told is kept: it has not ended, and its trace is
    /// sampled.
    pub fn is_recording(&self) -> bool {
        self.0.is_recording()
    }

    /// Names it `name`, in place of the name it was begun with.
    pub fn name(&self, name: &str) {
        self.0.name(name);
    }

    /// Says `value` of it under `key`, through the redactor.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a value that is no string, int, float or bool.
    pub fn set(&self, key: &str, value: &Zval) -> PhpResult<()> {
        let attribute = super::attribute(key, value)?;
        called(self.0.set(&Value::Array(vec![attribute]).to_string()))
    }

    /// Says each of `attributes`, `[$key => $value, …]`, of it, through the
    /// redactor.
    ///
    /// # Errors
    ///
    /// As `set()`.
    pub fn set_all(&self, attributes: &ZendHashTable) -> PhpResult<()> {
        called(
            self.0
                .set(&super::attributes(Some(attributes))?.to_string()),
        )
    }

    /// Says how it went: `unset`, `ok`, or `error`, for the reason `words`
    /// give, which pass through the redactor.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a code there is not.
    pub fn status(&self, code: &str, words: Option<&str>) -> PhpResult<()> {
        let status = match code {
            "error" => json!({ "error": words.unwrap_or_default() }),
            code => json!(code),
        };
        called(self.0.status(&status.to_string()))
    }

    /// Ends it at the time `clock` tells, keeping it to be sent where its
    /// trace is sampled.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what it throws.
    pub fn end(&self, clock: Option<&Zval>) -> PhpResult<()> {
        self.0.end(now(clock)?);
        Ok(())
    }

    /// What a dump shows of it: its context's ids.
    ///
    /// # Errors
    ///
    /// As `context()`.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let context = self.context()?;
        super::shown(&[
            ("traceId", context.get_trace_id()),
            ("spanId", context.get_span_id()),
            ("recording", self.is_recording().to_string()),
        ])
    }
}

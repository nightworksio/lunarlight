//! `Lunarlight\Native\Trace\…`: traces, metrics and logs as OpenTelemetry
//! carries them, over the bridge's `trace`.
//!
//! The classes are the Rust API in the style of the extension's other
//! components:
//!
//! - `SpanContext::read($traceparent)`, `TraceState::read($values)` and
//!   `SpanContext::received($headers)` read W3C Trace Context's headers,
//!   and a context's `carried()` writes the headers a request it sends
//!   carries it on in;
//! - a `Tracer` begins each `Span` and keeps it once it ends, a `Meter`
//!   counts with a `Counter` and measures with a `Histogram`, and a
//!   `Logger` keeps each record of a severity: each text through the
//!   `Redactor` each is made with;
//! - `take()` writes what is held as an `Export`, the request that sends it
//!   to the `Endpoint`, which the application's client sends; `settle()`
//!   counts what its `Answer` says came of it, and `flush()` does both
//!   through a callable.
//!
//! A header that cannot be read is a `TraceparentError` or a
//! `TraceStateError` of its kind, and what a collector did not take an
//! `ExportError`, which says how many records were lost, whether the next
//! request may fare better and the status it answered with.
//!
//! An endpoint's whole address and its headers are secrets: an endpoint
//! and an export show the encoding and the host alone, and the address and
//! each header that holds a secret leave an export as a
//! `Lunarlight\Secret\Secret`. Each reads the time from the clock it is
//! handed, a `Lunarlight\Clock\Clock` or a PSR-20 `ClockInterface`, and
//! draws a span's ids from the `Random\Randomizer` it is handed: PHP's
//! own, where either is left out.

mod context;
mod export;
mod logger;
mod meter;
mod tracer;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ArrayKey, ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use serde_json::{Value, json};

use crate::failure::refused;
use crate::{bridged, failure, php, time};

use context::context;
pub(crate) use context::{SpanContext, TraceState};
pub(crate) use export::{Answer, Endpoint, Export};
pub(crate) use logger::Logger;
pub(crate) use meter::{Counter, Histogram, Meter};
pub(crate) use tracer::{Span, Tracer};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<TraceState>()
        .class::<SpanContext>()
        .class::<Limits>()
        .class::<Scope>()
        .class::<Endpoint>()
        .class::<Export>()
        .class::<Answer>()
        .class::<Tracer>()
        .class::<Span>()
        .class::<Meter>()
        .class::<Counter>()
        .class::<Histogram>()
        .class::<Logger>()
}

/// A `traceparent` that cannot be read, with its `kind`, such as
/// `malformed`.
pub(crate) const TRACEPARENT_ERROR: failure::Exception = failure::Exception {
    name: "Lunarlight\\Native\\Trace\\TraceparentError",
    fields: &["kind"],
};

/// A `tracestate` that cannot be read, with its `kind`, such as `key`.
pub(crate) const TRACESTATE_ERROR: failure::Exception = failure::Exception {
    name: "Lunarlight\\Native\\Trace\\TraceStateError",
    fields: &["kind"],
};

/// Records a collector did not take: its `kind`, `unanswered`, `refused`
/// or `failed`, how many `records` were lost, whether the next request
/// `mayPass`, and the `status` it answered with, or `null`. It never names
/// the collector's address.
pub(crate) const EXPORT_ERROR: failure::Exception = failure::Exception {
    name: "Lunarlight\\Native\\Trace\\ExportError",
    fields: &["kind", "records", "mayPass", "status"],
};

/// The exception of `failure`, by its kind: a header's, an export's, or a
/// `ValueError` for what the bridge does not take.
fn thrown(failure: &Failure) -> PhpException {
    match failure.kind {
        "malformed" | "forbidden_version" | "trailing" | "zero_trace_id" | "zero_parent_id" => {
            TRACEPARENT_ERROR.of_kind(failure)
        }
        "member" | "key" | "value" | "repeated" | "too_many" => TRACESTATE_ERROR.of_kind(failure),
        "unanswered" | "refused" | "failed" => {
            export_error(failure).unwrap_or_else(|failed| failed)
        }
        _ => refused(failure),
    }
}

/// The `ExportError` of `failure`, or what failed as it was made.
fn export_error(failure: &Failure) -> Result<PhpException, PhpException> {
    let field = |name: &str| failure.detail.get(name);
    let (mut kind, mut counted, mut passes, mut status) =
        (Zval::new(), Zval::new(), Zval::new(), Zval::new());
    kind.set_string(failure.kind, false)?;
    counted.set_long(field("records").and_then(Value::as_i64).unwrap_or_default());
    passes.set_bool(
        field("may_pass")
            .and_then(Value::as_bool)
            .unwrap_or_default(),
    );
    // A status the collector did not answer with is `null`.
    status.set_null();
    if let Some(answered) = field("status").and_then(Value::as_i64) {
        status.set_long(answered);
    }
    Ok(EXPORT_ERROR.thrown(&failure.message, vec![kind, counted, passes, status]))
}

/// What the bridge answers, its failure thrown as the exception of its
/// kind.
fn called<T>(answered: Result<T, Failure>) -> Result<T, PhpException> {
    answered.map_err(|failure| thrown(&failure))
}

/// The milliseconds since the Unix epoch the clock `clock` tells, a
/// `Lunarlight\Clock\Clock` or a PSR-20 `ClockInterface`, or PHP's own
/// where it is left out.
///
/// # Errors
///
/// As [`time::told`].
fn now(clock: Option<&Zval>) -> Result<f64, PhpException> {
    let instant = time::told(clock)?;
    // An instant's second is split in two halves a double holds exactly,
    // as one of 64 bits it does not.
    let second = instant.as_second();
    let halves = i32::try_from(second >> 32)
        .ok()
        .zip(u32::try_from(second & 0xFFFF_FFFF).ok());
    // Made before it is known to be needed, as each half of an i64 is held,
    // and a closure for it would be code no instant runs.
    let unheld = failure::failed("the clock told an instant that cannot be read", second);
    let (high, low) = halves.ok_or(unheld)?;
    let seconds = f64::from(high) * 4_294_967_296.0 + f64::from(low);
    Ok(seconds * 1000.0 + f64::from(instant.subsec_microsecond()) / 1000.0)
}

/// The attributes of `given`, `[$key => $value, …]`, as the bridge reads
/// them: a value is a string, a whole number, a float or a bool, or a list
/// of one of these.
///
/// # Errors
///
/// A `TypeError` for a key that is no text or a value of another type.
fn attributes(given: Option<&ZendHashTable>) -> Result<Value, PhpException> {
    let mut written = Vec::new();
    for (key, value) in given.into_iter().flat_map(ZendHashTable::iter) {
        written.push(attribute(&key.to_string(), value)?);
    }
    Ok(Value::Array(written))
}

/// One attribute as the bridge reads it.
///
/// # Errors
///
/// A `TypeError` for a value of another type, a list of values of several
/// types among them.
fn attribute(key: &str, value: &Zval) -> Result<Value, PhpException> {
    let refused = || {
        failure::type_error(
            "an attribute's value is a string, an int, a float or a bool, or a list of one of them",
        )
    };
    let Some(list) = value.array() else {
        let (kind, value) = said(value).ok_or_else(refused)?;
        return Ok(json!({ "key": key, kind: value }));
    };
    if !list.has_sequential_keys() && !list.is_empty() {
        return Err(refused());
    }
    let values: Option<Vec<(&str, Value)>> = list.values().map(said).collect();
    let values = values.ok_or_else(refused)?;
    // A whole number among floats is a float, as PHP takes one for the
    // other, and an empty list, which says nothing of its kind, one of
    // texts.
    let of = if values.iter().any(|(kind, _)| *kind == "double") {
        "double"
    } else {
        values.first().map_or("text", |(kind, _)| *kind)
    };
    let alike = |kind: &str| kind == of || (of == "double" && kind == "int");
    if !values.iter().all(|(kind, _)| alike(kind)) {
        return Err(refused());
    }
    let values: Vec<Value> = values.into_iter().map(|(_, value)| value).collect();
    let kinds = format!("{of}s");
    Ok(json!({ "key": key, kinds: values }))
}

/// The kind of `value` as the bridge names it, and the value as it reads
/// it; none for a value of a type no attribute has.
fn said(value: &Zval) -> Option<(&'static str, Value)> {
    if let Some(flag) = value.is_bool().then(|| value.bool()).flatten() {
        return Some(("bool", json!(flag)));
    }
    if let Some(whole) = value.long() {
        return Some(("int", json!(whole)));
    }
    if let Some(double) = value.double() {
        let written = if double.is_nan() {
            json!("NaN")
        } else if double.is_infinite() {
            json!(if double > 0.0 {
                "Infinity"
            } else {
                "-Infinity"
            })
        } else {
            json!(double)
        };
        return Some(("double", written));
    }
    value.str().map(|text| ("text", json!(text)))
}

/// The headers of `given` as the bridge reads them, `[[name, value], …]`:
/// each entry `$name => $value` or `$name => [$value, …]`, as PSR-7's
/// `getHeaders()` answers, or a pair `[$name, $value]`, in the order they
/// came.
///
/// # Errors
///
/// A `TypeError` for a name or a value that is no string.
fn headers(given: &ZendHashTable) -> Result<String, PhpException> {
    let unread = || failure::type_error("a header is a name and a string");
    let mut written = Vec::new();
    for (key, value) in given {
        let name = (!matches!(key, ArrayKey::Long(_))).then(|| key.to_string());
        let text = |value: &Zval| value.str().map(str::to_owned).ok_or_else(unread);
        match (name, value.array()) {
            (None, Some(pair)) => {
                let mut pair = pair.values();
                let (Some(name), Some(value), None) = (pair.next(), pair.next(), pair.next())
                else {
                    return Err(unread());
                };
                written.push(json!([text(name)?, text(value)?]));
            }
            (Some(name), Some(values)) => {
                for value in values.values() {
                    written.push(json!([name, text(value)?]));
                }
            }
            (Some(name), None) => written.push(json!([name, text(value)?])),
            (None, None) => return Err(unread()),
        }
    }
    Ok(Value::Array(written).to_string())
}

/// How much is kept: how many records are held, how many go in one export,
/// how many attributes each keeps, how long a text is kept, in bytes, how
/// long a record waits before it is due to be sent, how many sets of
/// attributes a metric keeps, and how many bytes the records held take
/// together.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Limits {
    records: i64,
    batch: i64,
    attributes: i64,
    value: i64,
    wait_ms: i64,
    series: i64,
    bytes: i64,
}

#[php_impl]
impl Limits {
    /// The limits, each left out its default.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a limit below zero, or a batch or a count of
    /// records of none.
    #[php(defaults(
        records = 2048,
        batch = 512,
        attributes = 128,
        value = 4096,
        wait_ms = 5000,
        series = 2000,
        bytes = 8_388_608
    ))]
    pub fn __construct(
        records: i64,
        batch: i64,
        attributes: i64,
        value: i64,
        wait_ms: i64,
        series: i64,
        bytes: i64,
    ) -> Result<Self, PhpException> {
        if [records, batch, attributes, value, wait_ms, series, bytes]
            .iter()
            .any(|limit| *limit < 0)
            || records == 0
            || batch == 0
        {
            return Err(failure::value_error(
                "a limit is a whole number of zero or more, and a batch and the records held one or more",
            ));
        }
        Ok(Self {
            records,
            batch,
            attributes,
            value,
            wait_ms,
            series,
            bytes,
        })
    }

    /// How many records are held.
    #[php(getter)]
    pub fn get_records(&self) -> i64 {
        self.records
    }

    /// How many records go in one export.
    #[php(getter)]
    pub fn get_batch(&self) -> i64 {
        self.batch
    }

    /// How many attributes each record keeps.
    #[php(getter)]
    pub fn get_attributes(&self) -> i64 {
        self.attributes
    }

    /// How long a text is kept, in bytes.
    #[php(getter)]
    pub fn get_value(&self) -> i64 {
        self.value
    }

    /// How long a record waits before it is due to be sent, in
    /// milliseconds.
    #[php(getter)]
    pub fn get_wait_ms(&self) -> i64 {
        self.wait_ms
    }

    /// How many sets of attributes a metric keeps.
    #[php(getter)]
    pub fn get_series(&self) -> i64 {
        self.series
    }

    /// How many bytes the records held take together.
    #[php(getter)]
    pub fn get_bytes(&self) -> i64 {
        self.bytes
    }
}

impl Limits {
    fn written(&self) -> Value {
        json!({
            "records": self.records,
            "batch": self.batch,
            "attributes": self.attributes,
            "value": self.value,
            "wait_ms": self.wait_ms,
            "series": self.series,
            "bytes": self.bytes,
        })
    }
}

/// The library that writes what is kept, and its version.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Scope")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Scope {
    name: String,
    version: Option<String>,
}

#[php_impl]
impl Scope {
    /// The scope of the library `name`, at `version`.
    pub fn __construct(name: String, version: Option<String>) -> Self {
        Self { name, version }
    }

    /// The library's name.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// The library's version, or `null` where it is not told.
    #[php(getter)]
    pub fn get_version(&self) -> Option<String> {
        self.version.clone()
    }
}

/// The configuration a tracer, a meter and a logger are made from, as the
/// bridge reads it.
fn described(
    service: &str,
    resource: Option<&ZendHashTable>,
    limits: Option<&Limits>,
    scope: Option<&Scope>,
) -> Result<serde_json::Map<String, Value>, PhpException> {
    let mut described = serde_json::Map::new();
    described.insert("service".to_owned(), json!(service));
    described.insert("resource".to_owned(), attributes(resource)?);
    if let Some(limits) = limits {
        described.insert("limits".to_owned(), limits.written());
    }
    if let Some(scope) = scope {
        described.insert(
            "scope".to_owned(),
            json!({ "name": scope.name, "version": scope.version }),
        );
    }
    Ok(described)
}

/// What came of every record so far, as the bridge counted it: `ended`,
/// `dropped`, `undrawn`, `sent`, `rejected` and `failed`.
fn counts(written: &str) -> Result<ZBox<ZendHashTable>, PhpException> {
    let read: serde_json::Map<String, Value> = bridged::typed(written)?;
    let mut counted = ZendHashTable::new();
    for (name, count) in read {
        counted.insert(name.as_str(), count.as_i64().unwrap_or_default())?;
    }
    Ok(counted)
}

/// What a dump shows of an object: `fields`, by their names.
fn shown(fields: &[(&str, String)]) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut shown = ZendHashTable::new();
    for (name, value) in fields {
        shown.insert(*name, value.as_str())?;
    }
    Ok(shown)
}

/// The bytes of `value`, a string a randomizer answered.
fn drawn(value: &Zval) -> Result<Vec<u8>, PhpException> {
    // Made before it is known to be needed, as `getBytes()` and
    // `random_bytes()` answer a string or throw, and a closure for it would
    // be code no call runs.
    let none = failure::type_error("the randomizer answered no bytes");
    php::bytes(value).map(<[u8]>::to_vec).ok_or(none)
}

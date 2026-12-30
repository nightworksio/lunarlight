//! `Lunarlight\Trace\…`: traces, metrics and logs as OpenTelemetry
//! carries them, over the crate.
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
mod errors;
mod export;
mod logger;
mod meter;
mod tracer;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ArrayKey, ZendHashTable, Zval};
use lunarlight_rand::RandomError;
use lunarlight_trace::{Counts, Value};

use crate::identity::Classes;
use crate::{failure, number, php};

pub(crate) use context::{SpanContext, TraceState};
pub(crate) use errors::{ExportError, TraceStateError, TraceparentError};
pub(crate) use export::{Answer, Endpoint, Export};
pub(crate) use logger::Logger;
pub(crate) use meter::{Counter, Histogram, Meter};
pub(crate) use tracer::{Span, Tracer};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<TraceparentError>()
        .identity_class::<TraceStateError>()
        .identity_class::<ExportError>()
        .identity_class::<TraceState>()
        .identity_class::<SpanContext>()
        .identity_class::<Limits>()
        .identity_class::<Scope>()
        .identity_class::<Endpoint>()
        .identity_class::<Export>()
        .identity_class::<Answer>()
        .identity_class::<Tracer>()
        .identity_class::<Span>()
        .identity_class::<Meter>()
        .identity_class::<Counter>()
        .identity_class::<Histogram>()
        .identity_class::<Logger>()
}

/// The attributes of `given`, `[$key => $value, …]`, as the crate takes
/// them: a value is a string, a whole number, a float or a bool, or a list
/// of one of these.
///
/// # Errors
///
/// A `TypeError` for a key that is no text or a value of another type.
fn attributes(given: Option<&ZendHashTable>) -> Result<Vec<(String, Value)>, PhpException> {
    let mut told = Vec::new();
    for (key, value) in given.into_iter().flat_map(ZendHashTable::iter) {
        told.push((key.to_string(), attribute(value)?));
    }
    Ok(told)
}

/// The value of one attribute.
///
/// # Errors
///
/// A `TypeError` for a value of another type, a list of values of several
/// types among them.
fn attribute(value: &Zval) -> Result<Value, PhpException> {
    let refused = || {
        failure::type_error(
            "an attribute's value is a string, an int, a float or a bool, or a list of one of them",
        )
    };
    let Some(list) = value.array() else {
        return said(value).map(Said::value).ok_or_else(refused);
    };
    if !list.has_sequential_keys() && !list.is_empty() {
        return Err(refused());
    }
    let values: Option<Vec<Said>> = list.values().map(said).collect();
    let values = values.ok_or_else(refused)?;
    // A whole number among floats is a float, as PHP takes one for the
    // other, and an empty list, which says nothing of its kind, one of
    // texts.
    let listed = if values.iter().any(|value| matches!(value, Said::Double(_))) {
        listed(values, Said::double)
    } else {
        match values.first() {
            Some(Said::Int(_)) => listed(values, Said::int),
            Some(Said::Bool(_)) => listed(values, Said::bool),
            _ => listed(values, Said::text),
        }
    };
    listed.ok_or_else(refused)
}

/// `values` as a list of one type, each read by `read`, or none where one
/// is of another.
fn listed<T>(values: Vec<Said>, read: impl Fn(Said) -> Option<T>) -> Option<Value>
where
    Value: From<Vec<T>>,
{
    let read: Option<Vec<T>> = values.into_iter().map(read).collect();
    read.map(Value::from)
}

/// A value of an attribute, of the type PHP holds it as.
enum Said {
    Bool(bool),
    Int(i64),
    Double(f64),
    Text(String),
}

impl Said {
    /// The attribute's value it is on its own.
    fn value(self) -> Value {
        match self {
            Self::Bool(flag) => Value::from(flag),
            Self::Int(whole) => Value::from(whole),
            Self::Double(double) => Value::from(double),
            Self::Text(text) => Value::from(text),
        }
    }

    /// It as a float of a list of them: a float, or a whole number.
    fn double(self) -> Option<f64> {
        match self {
            Self::Double(double) => Some(double),
            Self::Int(whole) => Some(double(whole)),
            Self::Bool(_) | Self::Text(_) => None,
        }
    }

    /// It as a whole number of a list of them.
    const fn int(self) -> Option<i64> {
        match self {
            Self::Int(whole) => Some(whole),
            Self::Bool(_) | Self::Double(_) | Self::Text(_) => None,
        }
    }

    /// It as a bool of a list of them.
    const fn bool(self) -> Option<bool> {
        match self {
            Self::Bool(flag) => Some(flag),
            Self::Int(_) | Self::Double(_) | Self::Text(_) => None,
        }
    }

    /// It as a text of a list of them.
    fn text(self) -> Option<String> {
        match self {
            Self::Text(text) => Some(text),
            Self::Bool(_) | Self::Int(_) | Self::Double(_) => None,
        }
    }
}

/// The value `value` holds of a type an attribute has, none for another.
fn said(value: &Zval) -> Option<Said> {
    // `is_bool` asks the zval itself, where the readers below look through a
    // reference.
    let value = value.dereference();
    if let Some(flag) = value.is_bool().then(|| value.bool()).flatten() {
        return Some(Said::Bool(flag));
    }
    if let Some(whole) = value.long() {
        return Some(Said::Int(whole));
    }
    if let Some(double) = value.double() {
        return Some(Said::Double(double));
    }
    value.str().map(|text| Said::Text(text.to_owned()))
}

/// `whole` as the float nearest it, as PHP reads a whole number among
/// floats. Each half of it is a float exactly, so the sum of them is
/// rounded once, to the float nearest the number.
fn double(whole: i64) -> f64 {
    let [a, b, c, d, e, f, g, h] = whole.to_le_bytes();
    let (low, high) = (
        u32::from_le_bytes([a, b, c, d]),
        i32::from_le_bytes([e, f, g, h]),
    );
    f64::from(high) * 4_294_967_296.0 + f64::from(low)
}

/// The headers of `given`, `(name, value)` each: each entry `$name =>
/// $value` or `$name => [$value, …]`, as PSR-7's `getHeaders()` answers, or
/// a pair `[$name, $value]`, in the order they came.
///
/// # Errors
///
/// A `TypeError` for a name or a value that is no string.
fn headers(given: &ZendHashTable) -> Result<Vec<(String, String)>, PhpException> {
    let unread = || failure::type_error("a header is a name and a string");
    let mut read = Vec::new();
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
                read.push((text(name)?, text(value)?));
            }
            (Some(name), Some(values)) => {
                for value in values.values() {
                    read.push((name.clone(), text(value)?));
                }
            }
            (Some(name), None) => read.push((name, text(value)?)),
            (None, None) => return Err(unread()),
        }
    }
    Ok(read)
}

/// How much is kept: how many records are held, how many go in one export,
/// how many attributes each keeps, how long a text is kept, in bytes, how
/// long a record waits before it is due to be sent, how many sets of
/// attributes a metric keeps, and how many bytes the records held take
/// together.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits {
    records: i64,
    batch: i64,
    attributes: i64,
    value: i64,
    wait_ms: i64,
    series: i64,
    bytes: i64,
    engine: lunarlight_trace::Limits,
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
        waitMs = 5000,
        series = 2000,
        bytes = 8_388_608
    ))]
    pub fn __construct(
        records: i64,
        batch: i64,
        attributes: i64,
        value: i64,
        waitMs: i64,
        series: i64,
        bytes: i64,
    ) -> Result<Self, PhpException> {
        // A limit below zero is a size of none, as is one past what a size
        // holds, which only a build of 32 bits has.
        let sizes = [records, batch, attributes, value, series, bytes]
            .map(|limit| usize::try_from(limit).ok());
        let (
            Some(wait),
            [
                Some(most),
                Some(each),
                Some(kept),
                Some(long),
                Some(sets),
                Some(held),
            ],
        ) = (u64::try_from(waitMs).ok(), sizes)
        else {
            return Err(unlimited());
        };
        if most == 0 || each == 0 {
            return Err(unlimited());
        }
        let engine = lunarlight_trace::Limits::new()
            .records(most)
            .batch(each)
            .attributes(kept)
            .value(long)
            .wait(Duration::from_millis(wait))
            .series(sets)
            .bytes(held);
        Ok(Self {
            records,
            batch,
            attributes,
            value,
            wait_ms: waitMs,
            series,
            bytes,
            engine,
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

/// The refusal of limits that hold none.
fn unlimited() -> PhpException {
    failure::value_error(
        "a limit is a whole number of zero or more, and a batch and the records held one or more",
    )
}

/// The library that writes what is kept, and its version.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Scope")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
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

impl Scope {
    /// The crate's scope.
    fn engine(&self) -> lunarlight_trace::Scope {
        let scope = lunarlight_trace::Scope::new(&self.name);
        match &self.version {
            Some(version) => scope.version(version),
            None => scope,
        }
    }
}

/// What a tracer, a meter and a logger are made with beside their service:
/// the resource that says it, the limits they keep to and the scope they
/// write under, each left out its default.
struct Described {
    resource: Vec<(String, Value)>,
    limits: lunarlight_trace::Limits,
    scope: lunarlight_trace::Scope,
}

/// What `resource`, `limits` and `scope` describe.
///
/// # Errors
///
/// A `TypeError` for an attribute of the resource that is no string, int,
/// float or bool.
fn described(
    resource: Option<&ZendHashTable>,
    limits: Option<&Limits>,
    scope: Option<&Scope>,
) -> Result<Described, PhpException> {
    Ok(Described {
        resource: attributes(resource)?,
        limits: limits.map_or_else(lunarlight_trace::Limits::new, |limits| limits.engine),
        scope: scope.map_or_else(lunarlight_trace::Scope::default, Scope::engine),
    })
}

/// What came of every record so far: `ended`, `dropped`, `undrawn`,
/// `sent`, `rejected` and `failed`.
///
/// # Errors
///
/// Memory for the array.
fn counts(counts: Counts) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut counted = ZendHashTable::new();
    let each = [
        ("ended", counts.ended),
        ("dropped", counts.dropped),
        ("undrawn", counts.undrawn),
        ("sent", counts.sent),
        ("rejected", counts.rejected),
        ("failed", counts.failed),
    ];
    for (name, count) in each {
        counted.insert(name, number::whole(count))?;
    }
    Ok(counted)
}

/// The random bytes the crate's tracer draws a span's ids from: those PHP's
/// randomizer drew for the span being begun, handed over before it is
/// begun, as the tracer cannot call PHP back. A span drawn too few of is
/// not begun, and counted.
#[derive(Clone, Default)]
struct Drawn(Arc<Mutex<Vec<u8>>>);

impl Drawn {
    /// The bytes it holds, to be drawn from.
    fn held(&self) -> std::sync::MutexGuard<'_, Vec<u8>> {
        // Nothing that holds the lock can panic, so a poisoned lock holds
        // what it held.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl lunarlight_rand::Random for Drawn {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        let mut held = self.held();
        let taken = held
            .get(..bytes.len())
            .ok_or_else(|| RandomError::Unavailable {
                detail: "the randomizer drew too few bytes".to_owned(),
            })?;
        bytes.copy_from_slice(taken);
        let rest = held.split_off(bytes.len());
        *held = rest;
        Ok(())
    }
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
    // `getBytes()` and `random_bytes()` answer a string or throw.
    let drawn = php::bytes(value).map(<[u8]>::to_vec);
    drawn
        .ok_or("the randomizer answered no bytes")
        .map_err(failure::type_error)
}

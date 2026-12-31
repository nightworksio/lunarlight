//! A meter, its counters and its histograms.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::trace as bridge;
use serde_json::{Value, json};

use super::export::{Answer, Endpoint, Export, Settles, sent, settle};
use super::{Limits, Scope, attributes, called, counts, described, now};
use crate::failure;
use crate::redact::Redactor;

/// What counts and measures a service's work, each set of attributes
/// through the redactor.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Meter")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Meter {
    engine: bridge::Meter,
    temporality: String,
}

#[php_impl]
impl Meter {
    /// The attribute a point is counted under once a metric holds as many
    /// sets of attributes as its limits allow.
    const OVERFLOW: &str = "otel.metric.overflow";

    /// The meter of `service`, started at the time `clock` tells, its points
    /// counting what came since they were last taken, `delta`, or
    /// everything since it started, `cumulative`; each set of attributes
    /// through `redactor`, the resource saying `resource` of the service,
    /// kept to `limits` and written under `scope`.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a temporality there is not, a `TypeError` for an
    /// attribute that is no string, int, float or bool or a clock of
    /// another type, and what the clock throws.
    pub fn __construct(
        service: &str,
        redactor: &Redactor,
        temporality: String,
        resource: Option<&ZendHashTable>,
        limits: Option<&Limits>,
        scope: Option<&Scope>,
        clock: Option<&Zval>,
    ) -> Result<Self, PhpException> {
        let mut described = described(service, resource, limits, scope)?;
        described.insert("temporality".to_owned(), json!(temporality));
        let described = Value::Object(described).to_string();
        let engine = called(bridge::Meter::new(
            &described,
            redactor.bridge(),
            now(clock)?,
        ))?;
        Ok(Self {
            engine,
            temporality,
        })
    }

    /// The bounds of a histogram's buckets where none are given, as
    /// OpenTelemetry has them.
    pub fn default_bounds() -> Vec<f64> {
        vec![
            0.0, 5.0, 10.0, 25.0, 50.0, 75.0, 100.0, 250.0, 500.0, 750.0, 1000.0, 2500.0, 5000.0,
            7500.0, 10000.0,
        ]
    }

    /// The bounds OpenTelemetry's semantic conventions give a duration in
    /// seconds.
    pub fn seconds_bounds() -> Vec<f64> {
        vec![
            0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
        ]
    }

    /// What its points count: `delta` or `cumulative`.
    #[php(getter)]
    pub fn get_temporality(&self) -> String {
        self.temporality.clone()
    }

    /// The counter `name`: one that only ever grows. Asked for again by the
    /// same name, the meter hands out the same one.
    pub fn counter(&self, name: &str, description: Option<&str>, unit: Option<&str>) -> Counter {
        Counter {
            engine: self.engine.counter(
                name,
                description.unwrap_or_default(),
                unit.unwrap_or_default(),
            ),
            name: name.to_owned(),
        }
    }

    /// The histogram `name`, its buckets bounded by `bounds`: those that are
    /// numbers, in rising order, each once; `defaultBounds()` where they are
    /// left out. Asked for again by the same name, the meter hands out the
    /// same one, with the bounds it was first given.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge reads the bounds written here.
    pub fn histogram(
        &self,
        name: &str,
        description: Option<&str>,
        unit: Option<&str>,
        bounds: Option<Vec<f64>>,
    ) -> Result<Histogram, PhpException> {
        let bounds = bounds.map_or(Value::Null, |bounds| {
            json!(
                bounds
                    .into_iter()
                    .filter(|bound| bound.is_finite())
                    .collect::<Vec<_>>()
            )
        });
        let engine = self.engine.histogram(
            name,
            description.unwrap_or_default(),
            unit.unwrap_or_default(),
            &bounds.to_string(),
        );
        let engine = called(engine)?;
        Ok(Histogram {
            engine,
            name: name.to_owned(),
        })
    }

    /// Every metric as it stands at the time `clock` tells, written as the
    /// request that sends it to `endpoint`; `null` where there is no point
    /// to send.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what it throws.
    pub fn take(
        &self,
        endpoint: &Endpoint,
        clock: Option<&Zval>,
    ) -> Result<Option<Export>, PhpException> {
        let at = now(clock)?;
        self.engine
            .take(&endpoint.engine, at)
            .map(Export::of)
            .transpose()
    }

    /// Counts what `answer` says came of `export`, and answers how many
    /// points the collector took.
    ///
    /// # Errors
    ///
    /// An `ExportError` where the collector did not take them.
    pub fn settle(&self, export: &Export, answer: &Answer) -> Result<usize, PhpException> {
        settle(self, export, answer)
    }

    /// Takes every metric and sends it to `endpoint` through `send`, and
    /// answers how many points the collector took.
    ///
    /// # Errors
    ///
    /// As `Tracer::flush()`.
    pub fn flush(
        &self,
        endpoint: &Endpoint,
        send: &Zval,
        clock: Option<&Zval>,
    ) -> Result<usize, PhpException> {
        sent(self, 1, &mut || self.take(endpoint, clock), send)
    }

    /// What came of every point so far.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn counts(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        counts(&self.engine.counts())
    }

    /// Every metric as Prometheus' text, at the time `clock` tells, counted
    /// from when the meter started.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what it throws.
    pub fn prometheus(&self, clock: Option<&Zval>) -> Result<String, PhpException> {
        Ok(self.engine.prometheus(now(clock)?))
    }

    /// What a dump shows of it: its temporality, and what came of its
    /// points.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = self.counts()?;
        shown.insert("temporality", self.temporality.as_str())?;
        Ok(shown)
    }
}

impl Settles for Meter {
    fn settled(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Box<Failure>> {
        self.engine.settle(records, answer, body).map_err(Box::new)
    }
}

/// A sum that only ever grows, told by its attributes.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Counter")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Counter {
    engine: bridge::Counter,
    name: String,
}

#[php_impl]
impl Counter {
    /// Its name.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// Adds `value` to the sum of the set `attributes`, `[$key => $value]`.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a value below zero, and a `TypeError` for an
    /// attribute that is no string, int, float or bool.
    pub fn add(&self, value: i64, attributes: Option<&ZendHashTable>) -> Result<(), PhpException> {
        let value = u64::try_from(value)
            .map_err(|_| failure::value_error("a counter adds a whole number of zero or more"))?;
        called(
            self.engine
                .add(value, &self::attributes(attributes)?.to_string()),
        )
    }
}

/// What is measured of each piece of work, in buckets, told by its
/// attributes.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Histogram")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Histogram {
    engine: bridge::Histogram,
    name: String,
}

#[php_impl]
impl Histogram {
    /// Its name.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// Counts `value` in the buckets of the set `attributes`. A value that
    /// is no number, or is infinite, is passed over.
    ///
    /// # Errors
    ///
    /// A `TypeError` for an attribute that is no string, int, float or bool.
    pub fn record(
        &self,
        value: f64,
        attributes: Option<&ZendHashTable>,
    ) -> Result<(), PhpException> {
        called(
            self.engine
                .record(value, &self::attributes(attributes)?.to_string()),
        )
    }
}

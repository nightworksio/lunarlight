//! A meter, its counters and its histograms.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_trace::Temporality;

use super::export::{Answer, Endpoint, Export, sent, settle, settles_through_engine};
use super::{Limits, Scope, attributes, counts, described};
use crate::failure;
use crate::redact::Redactor;
use crate::time::{self, Told};

/// What counts and measures a service's work, each set of attributes
/// through the redactor.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Meter")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Meter {
    engine: lunarlight_trace::Meter,
    /// The moment PHP's clock told before the call that reads it.
    told: Told,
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
        let described = described(resource, limits, scope)?;
        let at = time::told(clock)?;
        let counted = Temporality::ALL
            .into_iter()
            .find(|each| each.name() == temporality)
            .ok_or_else(|| {
                failure::value_error("the temporality is none of delta and cumulative")
            })?;
        let mut metering =
            lunarlight_trace::Metering::new(service, redactor.engine().clone(), counted);
        for (key, value) in described.resource {
            metering = metering.resource(&key, value);
        }
        let metering = metering.limits(described.limits).scope(described.scope);
        let told = Told::default();
        told.set(at);
        Ok(Self {
            engine: metering.start(told.clone()),
            told,
            temporality,
        })
    }

    /// The bounds of a histogram's buckets where none are given, as
    /// OpenTelemetry has them.
    pub fn default_bounds() -> Vec<f64> {
        lunarlight_trace::DEFAULT_BOUNDS.to_vec()
    }

    /// The bounds OpenTelemetry's semantic conventions give a duration in
    /// seconds.
    pub fn seconds_bounds() -> Vec<f64> {
        lunarlight_trace::SECONDS_BOUNDS.to_vec()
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
    pub fn histogram(
        &self,
        name: &str,
        description: Option<&str>,
        unit: Option<&str>,
        bounds: Option<Vec<f64>>,
    ) -> Histogram {
        // A bound that is no number, or is infinite, bounds no bucket, as
        // every language passes it over.
        let bounds = bounds.map_or_else(
            || lunarlight_trace::DEFAULT_BOUNDS.to_vec(),
            |bounds| {
                bounds
                    .into_iter()
                    .filter(|bound| bound.is_finite())
                    .collect()
            },
        );
        let engine = self.engine.histogram(
            name,
            description.unwrap_or_default(),
            unit.unwrap_or_default(),
            &bounds,
        );
        Histogram {
            engine,
            name: name.to_owned(),
        }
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
        self.told.set(time::told(clock)?);
        let taken = self.engine.take(endpoint.engine());
        Ok(taken.map(|export| Export::of(export, endpoint.host())))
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
        counts(self.engine.counts())
    }

    /// Every metric as Prometheus' text, at the time `clock` tells, counted
    /// from when the meter started.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what it throws.
    pub fn prometheus(&self, clock: Option<&Zval>) -> Result<String, PhpException> {
        self.told.set(time::told(clock)?);
        Ok(self.engine.prometheus())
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

settles_through_engine!(Meter);

/// A sum that only ever grows, told by its attributes.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Counter")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Counter {
    engine: lunarlight_trace::Counter,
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
        self.engine.add(value, self::attributes(attributes)?);
        Ok(())
    }
}

/// What is measured of each piece of work, in buckets, told by its
/// attributes.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Histogram")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Histogram {
    engine: lunarlight_trace::Histogram,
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
        self.engine.record(value, self::attributes(attributes)?);
        Ok(())
    }
}

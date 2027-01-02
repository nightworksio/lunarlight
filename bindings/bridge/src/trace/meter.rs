//! A meter, its counters and its histograms.

use std::fmt;
use std::sync::Arc;

use lunarlight_trace::Temporality;

use super::{Described, Endpoint, Export, Host, Telling, counted};
use crate::failure::{Failure, read};
use crate::instant::Instant;
use crate::redact::Redactor;

/// What counts and measures a service's work, read at the time the host
/// tells it. It shows its temporality, how many instruments it holds and
/// what came of what it sent.
pub struct Meter {
    meter: lunarlight_trace::Meter,
    host: Arc<Host>,
}

impl Meter {
    /// The meter `described` configures, as the module's doc writes it,
    /// started at `now`, each text through `redactor`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `described` is not JSON of
    /// that shape, or names a temporality there is not.
    pub fn new(described: &str, redactor: &Redactor, now: Instant) -> Result<Self, Failure> {
        let mut described = Described::read(described, "meter")?;
        let named = described.temporality.as_deref().unwrap_or_default();
        let temporality = Temporality::ALL
            .into_iter()
            .find(|temporality| temporality.name() == named)
            .ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    "the temporality is none of delta and cumulative",
                )
            })?;
        let mut metering = lunarlight_trace::Metering::new(
            &described.service,
            redactor.engine().clone(),
            temporality,
        );
        for (key, value) in described.resource()? {
            metering = metering.resource(&key, value);
        }
        let metering = metering.limits(described.limits()).scope(described.scope());
        let host = Arc::new(Host::default());
        let meter = host.at(now.timestamp(), || {
            metering.start(Telling(Arc::clone(&host)))
        });
        Ok(Self { meter, host })
    }

    /// The counter `name`, which `description` says and which counts in
    /// `unit`. Asked for again by the same name, the meter hands out the
    /// same one.
    #[must_use]
    pub fn counter(&self, name: &str, description: &str, unit: &str) -> Counter {
        Counter(self.meter.counter(name, description, unit))
    }

    /// The histogram `name`, which `description` says and which measures in
    /// `unit`, its buckets bounded by `bounds`, a JSON list of numbers, or
    /// `null` for the default bounds. Asked for again by the same name, the
    /// meter hands out the same one, with the bounds it was first given.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `bounds` is not JSON of that
    /// shape.
    pub fn histogram(
        &self,
        name: &str,
        description: &str,
        unit: &str,
        bounds: &str,
    ) -> Result<Histogram, Failure> {
        let bounds: Option<Vec<f64>> = read(bounds)?;
        let bounds = bounds.unwrap_or_else(|| lunarlight_trace::DEFAULT_BOUNDS.to_vec());
        Ok(Histogram(self.meter.histogram(
            name,
            description,
            unit,
            &bounds,
        )))
    }

    /// Every metric read at `now`, written as the request that sends it to
    /// `endpoint`; none where there is no point to send. Of a meter whose
    /// temporality is delta, reading starts the next interval.
    #[must_use]
    pub fn take(&self, endpoint: &Endpoint, now: Instant) -> Option<Export> {
        self.host
            .at(now.timestamp(), || self.meter.take(&endpoint.endpoint))
            .map(|export| Export::of(export, endpoint.host()))
    }

    /// Counts what the collector answered of the `records` points an
    /// export sent, as [`Tracer::settle`](super::Tracer::settle) does.
    ///
    /// # Errors
    ///
    /// As [`Tracer::settle`](super::Tracer::settle).
    pub fn settle(&self, records: usize, answer: &str, body: &[u8]) -> Result<usize, Failure> {
        super::settle(&self.meter, records, answer, body)
    }

    /// What came of every point so far, as [`Tracer::counts`](super::Tracer::counts) writes it.
    #[must_use]
    pub fn counts(&self) -> String {
        counted(self.meter.counts())
    }

    /// Every metric as Prometheus' text, read at `now`, counted from when
    /// the meter started.
    #[must_use]
    pub fn prometheus(&self, now: Instant) -> String {
        self.host.at(now.timestamp(), || self.meter.prometheus())
    }
}

/// Its temporality, how many instruments it holds, and what came of what
/// it sent.
impl fmt::Debug for Meter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.meter, f)
    }
}

/// A sum that only ever grows, told by its attributes. It shows its name.
pub struct Counter(lunarlight_trace::Counter);

impl Counter {
    /// Adds `value` to the sum of the set `attributes`, a JSON list as the
    /// module's doc writes them.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `attributes` is not JSON of
    /// that shape.
    pub fn add(&self, value: u64, attributes: &str) -> Result<(), Failure> {
        self.0.add(value, super::attributes(attributes)?);
        Ok(())
    }
}

/// Its name.
impl fmt::Debug for Counter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// What is measured of each piece of work, in buckets, told by its
/// attributes. It shows its name.
pub struct Histogram(lunarlight_trace::Histogram);

impl Histogram {
    /// Counts `value` in the buckets of the set `attributes`, a JSON list
    /// as the module's doc writes them. A value that is no number, or is
    /// infinite, is passed over.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `attributes` is not JSON of
    /// that shape.
    pub fn record(&self, value: f64, attributes: &str) -> Result<(), Failure> {
        self.0.record(value, super::attributes(attributes)?);
        Ok(())
    }
}

/// Its name.
impl fmt::Debug for Histogram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

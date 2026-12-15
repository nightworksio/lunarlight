//! Counters and histograms: what a service counts and measures of its work,
//! each point told by its attributes, each through a redactor, and read as
//! OTLP's metrics with the temporality the service chose.
//!
//! A meter keeps every series it has been told of in memory, a counter's
//! sum or a histogram's buckets for each set of attributes, up to the most
//! its limits allow, past which a point is counted under the one set
//! OpenTelemetry names for what overflowed: so a value a client chooses,
//! such as a path, cannot grow a meter without bound.
//!
//! The temporality is chosen, never assumed. Cumulative points count from
//! when the meter started, as Prometheus reads every counter; delta points
//! count from the last time the meter was read, as a backend that sums
//! them itself asks for. Prometheus text is cumulative whichever is chosen,
//! as Prometheus reads nothing else.

use std::fmt;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lunarlight_clock::Clock;
use lunarlight_http::{Http, HttpError, Response};

use crate::attribute::{Attribute, Scrub, Value, scrubbed_all};
use crate::export::{Counts, Encoding, Endpoint, Export, ExportError, Signal, count, settled};
use crate::limits::Limits;
use crate::otlp::{Resource, Scope, json, proto};
use crate::prometheus;
use crate::tracer::nanos;

/// The key of the attribute every point counted past the most sets of
/// attributes a metric keeps is told by, as OpenTelemetry names it.
pub const OVERFLOW: &str = "otel.metric.overflow";

/// The bounds of a histogram's buckets that OpenTelemetry gives one that
/// names none of its own.
pub const DEFAULT_BOUNDS: [f64; 15] = [
    0.0, 5.0, 10.0, 25.0, 50.0, 75.0, 100.0, 250.0, 500.0, 750.0, 1000.0, 2500.0, 5000.0, 7500.0,
    10000.0,
];

/// The bounds, in seconds, that OpenTelemetry's semantic conventions give a
/// histogram of how long a request took.
pub const SECONDS_BOUNDS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

/// What a point of a metric counts from, as OTLP names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Temporality {
    /// From the last time the metric was read: each point is what happened
    /// since.
    Delta,
    /// From when the meter started: each point is everything so far.
    Cumulative,
}

impl Temporality {
    /// Every temporality, in the order OTLP numbers them.
    pub const ALL: [Self; 2] = [Self::Delta, Self::Cumulative];

    /// The number OTLP writes it as.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Delta => 1,
            Self::Cumulative => 2,
        }
    }

    /// Its word, in `snake_case`, the same in every language: the name OTLP
    /// gives it, without its `AGGREGATION_TEMPORALITY_`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Delta => "delta",
            Self::Cumulative => "cumulative",
        }
    }
}

/// The value of a point of a sum: a whole number, as a counter counts, or
/// a double.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Number {
    /// A whole number.
    Int(i64),
    /// A double.
    Double(f64),
}

/// A point of a sum: its attributes, through a redactor, the time it counts
/// from and the time it was read, and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct NumberPoint {
    attributes: Vec<Attribute>,
    start: u64,
    time: u64,
    value: Number,
}

impl NumberPoint {
    /// The point of `value` that counts from `start` and was read at
    /// `time`, each in nanoseconds since the Unix epoch, told by
    /// `attributes`, each passed through `scrub` and kept to as much as
    /// `limits` say.
    #[must_use]
    pub fn of(
        scrub: &(impl Scrub + ?Sized),
        limits: Limits,
        attributes: impl IntoIterator<Item = (String, Value)>,
        start: u64,
        time: u64,
        value: Number,
    ) -> Self {
        let (attributes, _) = scrubbed_all(
            scrub,
            attributes,
            limits.most_attributes(),
            limits.most_value(),
        );
        Self {
            attributes,
            start,
            time,
            value,
        }
    }

    /// What it is told by, as the redactor left it.
    #[must_use]
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// When it counts from, in nanoseconds since the Unix epoch.
    #[must_use]
    pub const fn start(&self) -> u64 {
        self.start
    }

    /// When it was read, in nanoseconds since the Unix epoch.
    #[must_use]
    pub const fn time(&self) -> u64 {
        self.time
    }

    /// Its value.
    #[must_use]
    pub const fn value(&self) -> Number {
        self.value
    }
}

/// What a histogram counted of one set of attributes: how many values,
/// their sum, the least and the most of them, and how many fell in each
/// bucket.
#[derive(Debug, Clone, PartialEq)]
pub struct Counted {
    /// How many values it counted.
    pub count: u64,
    /// Their sum.
    pub sum: f64,
    /// The least of them, where it counted one.
    pub min: Option<f64>,
    /// The most of them, where it counted one.
    pub max: Option<f64>,
    /// How many fell in each bucket, one more than there are bounds: the
    /// first for each value at most the first bound, the last for each
    /// value past the last.
    pub buckets: Vec<u64>,
}

impl Counted {
    /// Nothing counted, in a bucket for each of `bounds` and one past them.
    fn none(bounds: &[f64]) -> Self {
        Self {
            count: 0,
            sum: 0.0,
            min: None,
            max: None,
            buckets: vec![0; bounds.len().saturating_add(1)],
        }
    }

    /// Counts `value`, in the first bucket whose bound it is at most, as
    /// OpenTelemetry has a bound be the most of its bucket.
    fn count(&mut self, bounds: &[f64], value: f64) {
        let bucket = bounds.partition_point(|bound| *bound < value);
        if let Some(held) = self.buckets.get_mut(bucket) {
            *held = held.saturating_add(1);
        }
        self.count = self.count.saturating_add(1);
        self.sum += value;
        self.min = Some(self.min.map_or(value, |min| min.min(value)));
        self.max = Some(self.max.map_or(value, |max| max.max(value)));
    }
}

/// A point of a histogram: its attributes, through a redactor, the time it
/// counts from and the time it was read, its buckets' bounds and what it
/// counted.
#[derive(Debug, Clone, PartialEq)]
pub struct HistogramPoint {
    attributes: Vec<Attribute>,
    start: u64,
    time: u64,
    bounds: Vec<f64>,
    counted: Counted,
}

impl HistogramPoint {
    /// The point of what `counted` holds in buckets of `bounds`, which
    /// counts from `start` and was read at `time`, each in nanoseconds
    /// since the Unix epoch, told by `attributes`, each passed through
    /// `scrub` and kept to as much as `limits` say. Buckets are added or
    /// left out, as they hold nothing, so that there is one more than
    /// there are bounds.
    #[must_use]
    pub fn of(
        scrub: &(impl Scrub + ?Sized),
        limits: Limits,
        attributes: impl IntoIterator<Item = (String, Value)>,
        start: u64,
        time: u64,
        bounds: Vec<f64>,
        mut counted: Counted,
    ) -> Self {
        let (attributes, _) = scrubbed_all(
            scrub,
            attributes,
            limits.most_attributes(),
            limits.most_value(),
        );
        counted.buckets.resize(bounds.len().saturating_add(1), 0);
        Self {
            attributes,
            start,
            time,
            bounds,
            counted,
        }
    }

    /// What it is told by, as the redactor left it.
    #[must_use]
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// When it counts from, in nanoseconds since the Unix epoch.
    #[must_use]
    pub const fn start(&self) -> u64 {
        self.start
    }

    /// When it was read, in nanoseconds since the Unix epoch.
    #[must_use]
    pub const fn time(&self) -> u64 {
        self.time
    }

    /// The most of each bucket but the last, in rising order.
    #[must_use]
    pub fn bounds(&self) -> &[f64] {
        &self.bounds
    }

    /// What it counted.
    #[must_use]
    pub const fn counted(&self) -> &Counted {
        &self.counted
    }
}

/// What a metric's points are.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Data {
    /// A sum, as a counter keeps one.
    Sum {
        /// What its points count from.
        temporality: Temporality,
        /// Whether it only ever grows, as a counter's does.
        monotonic: bool,
        /// Its points, one for each set of attributes.
        points: Vec<NumberPoint>,
    },
    /// A histogram.
    Histogram {
        /// What its points count from.
        temporality: Temporality,
        /// Its points, one for each set of attributes.
        points: Vec<HistogramPoint>,
    },
}

/// A metric as it is read: its name, what it is and the unit it counts in,
/// and its points.
#[derive(Debug, Clone, PartialEq)]
pub struct Metric {
    name: String,
    description: String,
    unit: String,
    data: Data,
}

impl Metric {
    /// The metric `name`, which `description` says and which counts in
    /// `unit`, as UCUM writes it (`s`, `By`, `{request}`), of `data`.
    #[must_use]
    pub fn new(name: &str, description: &str, unit: &str, data: Data) -> Self {
        Self {
            name: name.to_owned(),
            description: description.to_owned(),
            unit: unit.to_owned(),
            data,
        }
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it is.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The unit it counts in.
    #[must_use]
    pub fn unit(&self) -> &str {
        &self.unit
    }

    /// Its points.
    #[must_use]
    pub const fn data(&self) -> &Data {
        &self.data
    }

    /// How many points it holds.
    #[must_use]
    pub fn points(&self) -> usize {
        match &self.data {
            Data::Sum { points, .. } => points.len(),
            Data::Histogram { points, .. } => points.len(),
        }
    }
}

/// What a service's metrics are, what they count from, and how much is
/// kept, before it is given the host's clock.
pub struct Metering {
    service: String,
    scrub: Arc<dyn Scrub>,
    temporality: Temporality,
    resource: Vec<(String, Value)>,
    scope: Scope,
    limits: Limits,
}

impl Metering {
    /// The metering of the service `service`, whose every point's
    /// attributes pass through `scrub` first, and whose points count as
    /// `temporality` says: chosen, as OTLP leaves it to the backend, and a
    /// backend reads one alone.
    ///
    /// Every metric is written under this crate's [`Scope`], and every
    /// limit is [`Limits::new`]'s.
    #[must_use]
    pub fn new(service: &str, scrub: impl Scrub + 'static, temporality: Temporality) -> Self {
        Self {
            service: service.to_owned(),
            scrub: Arc::new(scrub),
            temporality,
            resource: Vec::new(),
            scope: Scope::default(),
            limits: Limits::new(),
        }
    }

    /// The same, saying `key` of `value` of the service in every export:
    /// its version, where it runs. The value passes through the redactor
    /// as a point's attribute does.
    #[must_use]
    pub fn resource(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.resource.push((key.to_owned(), value.into()));
        self
    }

    /// The same, keeping as much as `limits` say.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The same, writing every metric under `scope`: the library that
    /// reads them, where it is not this crate.
    #[must_use]
    pub fn scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }

    /// The meter, reading the time it starts at and each time it is read
    /// from `clock`: the host's.
    #[must_use]
    pub fn start(self, clock: impl Clock + Send + 'static) -> Meter {
        let started = nanos(&clock);
        let resource = Resource::of(&self.scrub, self.limits, &self.service, self.resource);
        Meter(Arc::new(MeterInner {
            clock: Box::new(clock),
            resource,
            scope: self.scope,
            counts: Mutex::new(Counts::default()),
            scrub: self.scrub,
            temporality: self.temporality,
            limits: self.limits,
            started,
            kept: Mutex::new(Kept {
                read: started,
                instruments: Vec::new(),
            }),
        }))
    }
}

/// Its service, its temporality, its scope and its limits: its redactor
/// is its own, and its resource's values are the redactor's to see first.
impl fmt::Debug for Metering {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Metering")
            .field("service", &self.service)
            .field("temporality", &self.temporality)
            .field("scope", &self.scope)
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

/// What a meter holds, shared by each instrument it hands out.
struct MeterInner {
    clock: Box<dyn Clock + Send>,
    resource: Resource,
    scope: Scope,
    /// What came of every point taken to be sent.
    counts: Mutex<Counts>,
    scrub: Arc<dyn Scrub>,
    temporality: Temporality,
    limits: Limits,
    /// When it started, in nanoseconds since the Unix epoch.
    started: u64,
    kept: Mutex<Kept>,
}

/// Every instrument a meter handed out, and when its points were last read.
struct Kept {
    read: u64,
    instruments: Vec<Instrument>,
}

/// What an instrument is, and what it holds of each set of attributes.
struct Instrument {
    name: String,
    description: String,
    unit: String,
    shape: Shape,
}

/// A counter's sums, or a histogram's bounds and what it counted, of each
/// set of attributes it was told.
enum Shape {
    Counter(Vec<Series<u64>>),
    Histogram {
        bounds: Vec<f64>,
        series: Vec<Series<Counted>>,
    },
}

/// What an instrument holds of one set of attributes: everything since the
/// meter started, and what came since it was last read.
struct Series<T> {
    attributes: Vec<Attribute>,
    whole: T,
    since: Option<T>,
}

/// What counts its own values and measures, and reads them as metrics.
///
/// It reaches no runtime and sends nothing on its own: [`Meter::collect`]
/// reads every metric as it stands, and [`Meter::flush`] sends them to a
/// collector through any client. Cloning one is cheap, and shares what it
/// holds.
#[derive(Clone)]
pub struct Meter(Arc<MeterInner>);

impl Meter {
    /// The counter `name`, which `description` says and which counts in
    /// `unit`: one that only ever grows, as the number of requests does.
    /// Asked for again by the same name, the meter hands out the same one.
    #[must_use]
    pub fn counter(&self, name: &str, description: &str, unit: &str) -> Counter {
        self.instrument(name, description, unit, || Shape::Counter(Vec::new()));
        Counter(self.handle(name))
    }

    /// The histogram `name`, which `description` says and which measures in
    /// `unit`, its buckets bounded by `bounds`: those that are numbers, in
    /// rising order, each once. Asked for again by the same name, the meter
    /// hands out the same one, with the bounds it was first given.
    #[must_use]
    pub fn histogram(
        &self,
        name: &str,
        description: &str,
        unit: &str,
        bounds: &[f64],
    ) -> Histogram {
        self.instrument(name, description, unit, || {
            let mut bounds: Vec<f64> = bounds
                .iter()
                .copied()
                .filter(|bound| bound.is_finite())
                .collect();
            bounds.sort_by(f64::total_cmp);
            bounds.dedup();
            Shape::Histogram {
                bounds,
                series: Vec::new(),
            }
        });
        Histogram(self.handle(name))
    }

    /// Every metric as it stands now, in the order its instrument was first
    /// asked for: each set of attributes a point. A metric of no point is
    /// left out.
    ///
    /// Of a meter whose temporality is delta, each point is what came since
    /// it was last read, a set that was told nothing since is left out, and
    /// reading it starts the next interval.
    #[must_use]
    pub fn collect(&self) -> Vec<Metric> {
        let inner = &*self.0;
        let now = inner.now();
        let mut kept = inner.kept();
        let delta = inner.temporality == Temporality::Delta;
        let start = if delta { kept.read } else { inner.started };
        kept.read = now;
        let temporality = inner.temporality;
        kept.instruments
            .iter_mut()
            .filter_map(|instrument| {
                let data = match &mut instrument.shape {
                    Shape::Counter(series) => Data::Sum {
                        temporality,
                        monotonic: true,
                        points: read(series, delta)
                            .map(|(attributes, sum)| NumberPoint {
                                attributes,
                                start,
                                time: now,
                                value: Number::Int(i64::try_from(sum).unwrap_or(i64::MAX)),
                            })
                            .collect(),
                    },
                    Shape::Histogram { bounds, series } => Data::Histogram {
                        temporality,
                        points: read(series, delta)
                            .map(|(attributes, counted)| HistogramPoint {
                                attributes,
                                start,
                                time: now,
                                bounds: bounds.clone(),
                                counted,
                            })
                            .collect(),
                    },
                };
                let metric = Metric::new(
                    &instrument.name,
                    &instrument.description,
                    &instrument.unit,
                    data,
                );
                (metric.points() > 0).then_some(metric)
            })
            .collect()
    }

    /// Every metric as it stands now, counted from when the meter started,
    /// whatever its temporality: what Prometheus reads. Reading it starts
    /// no interval.
    #[must_use]
    pub fn cumulative(&self) -> Vec<Metric> {
        let inner = &*self.0;
        let now = inner.now();
        let kept = inner.kept();
        kept.instruments
            .iter()
            .filter_map(|instrument| {
                let data = match &instrument.shape {
                    Shape::Counter(series) => Data::Sum {
                        temporality: Temporality::Cumulative,
                        monotonic: true,
                        points: series
                            .iter()
                            .map(|series| NumberPoint {
                                attributes: series.attributes.clone(),
                                start: inner.started,
                                time: now,
                                value: Number::Int(i64::try_from(series.whole).unwrap_or(i64::MAX)),
                            })
                            .collect(),
                    },
                    Shape::Histogram { bounds, series } => Data::Histogram {
                        temporality: Temporality::Cumulative,
                        points: series
                            .iter()
                            .map(|series| HistogramPoint {
                                attributes: series.attributes.clone(),
                                start: inner.started,
                                time: now,
                                bounds: bounds.clone(),
                                counted: series.whole.clone(),
                            })
                            .collect(),
                    },
                };
                let metric = Metric::new(
                    &instrument.name,
                    &instrument.description,
                    &instrument.unit,
                    data,
                );
                (metric.points() > 0).then_some(metric)
            })
            .collect()
    }

    /// The temporality its points count by.
    #[must_use]
    pub fn temporality(&self) -> Temporality {
        self.0.temporality
    }

    /// Every metric as [`Meter::collect`] reads it, written as the request
    /// that sends it to `endpoint`; none where there is no point to send.
    /// What is taken is the caller's to send, and to hand back to
    /// [`Meter::settle`] with its answer. Of a meter whose temporality is
    /// delta, what is taken is not read again, whatever came of its send.
    #[must_use]
    pub fn take(&self, endpoint: &Endpoint) -> Option<Export> {
        let metrics = self.collect();
        let points = metrics
            .iter()
            .map(Metric::points)
            .fold(0, usize::saturating_add);
        if points == 0 {
            return None;
        }
        let inner = &*self.0;
        let body = match endpoint.encoding() {
            Encoding::Json => json::metrics(&inner.resource, &inner.scope, &metrics).into_bytes(),
            _ => proto::metrics(&inner.resource, &inner.scope, &metrics),
        };
        let mut counts = inner.counts();
        counts.ended = counts.ended.saturating_add(count(points));
        drop(counts);
        Some(endpoint.export(Signal::Metrics, points, body))
    }

    /// Counts what `answer` says came of the `records` points an export
    /// sent, and gives how many the collector took.
    ///
    /// # Errors
    ///
    /// [`ExportError`], where the collector did not answer, or answered
    /// with a status other than a success; its points are counted as
    /// failed.
    pub fn settle(
        &self,
        records: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, ExportError> {
        let settled = settled(Signal::Metrics, records, answer);
        self.0.counts().settle(records, &settled);
        settled
    }

    /// Takes every metric as it is called and sends it to `endpoint`
    /// through `http`, and
    /// gives how many points the collector took; none sent where there is
    /// none to send. A send cut before the collector answered counts its
    /// points as failed.
    ///
    /// # Errors
    ///
    /// [`ExportError`], as [`Meter::settle`] says.
    pub fn flush<'f, H>(
        &'f self,
        endpoint: &'f Endpoint,
        http: &'f H,
    ) -> impl Future<Output = Result<usize, ExportError>> + Send + 'f
    where
        H: Http + ?Sized,
    {
        // What is taken is taken as it is called, and counted as failed
        // where the send is dropped before the collector answered.
        let taken = self.take(endpoint).map(|export| {
            let records = export.records();
            let unsettled = Unsettled {
                meter: self,
                records,
            };
            (export, unsettled)
        });
        async move {
            let Some((export, unsettled)) = taken else {
                return Ok(0);
            };
            let records = export.records();
            let answer = http.send(export.into_request()).await;
            unsettled.settled();
            self.settle(records, &answer)
        }
    }

    /// What came of every point taken so far.
    #[must_use]
    pub fn counts(&self) -> Counts {
        *self.0.counts()
    }

    /// Every metric as Prometheus' text exposition reads it: counted from
    /// when the meter started, whatever its temporality, so that reading
    /// it starts no interval and takes nothing an export would send.
    #[must_use]
    pub fn prometheus(&self) -> String {
        prometheus::text(&self.cumulative())
    }

    /// Adds the instrument `name` where the meter holds none of that name,
    /// of the shape `shape` makes.
    fn instrument(&self, name: &str, description: &str, unit: &str, shape: impl FnOnce() -> Shape) {
        let mut kept = self.0.kept();
        if kept.instruments.iter().any(|held| held.name == name) {
            return;
        }
        kept.instruments.push(Instrument {
            name: name.to_owned(),
            description: description.to_owned(),
            unit: unit.to_owned(),
            shape: shape(),
        });
    }

    /// What an instrument of the name `name` keeps its values through.
    fn handle(&self, name: &str) -> Handle {
        Handle {
            meter: Arc::clone(&self.0),
            name: name.to_owned(),
        }
    }
}

/// Its temporality, how many instruments it holds, and what came of what
/// it sent: what they count is its collector's to see.
impl fmt::Debug for Meter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Meter")
            .field("temporality", &self.0.temporality)
            .field("instruments", &self.0.kept().instruments.len())
            .field("counts", &self.counts())
            .finish_non_exhaustive()
    }
}

impl MeterInner {
    /// The time now, in nanoseconds since the Unix epoch.
    fn now(&self) -> u64 {
        nanos(&*self.clock)
    }

    /// Every instrument, and when its points were last read.
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What came of every point taken to be sent.
    fn counts(&self) -> MutexGuard<'_, Counts> {
        self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `told`, passed through the redactor, each key once and in the order
    /// of the keys, so that a set told in another order is the same set.
    fn attributes(&self, told: Vec<(String, Value)>) -> Vec<Attribute> {
        let (mut attributes, _) = scrubbed_all(
            &self.scrub,
            told,
            self.limits.most_attributes(),
            self.limits.most_value(),
        );
        attributes.sort_by(|one, other| one.key().cmp(other.key()));
        attributes
    }

    /// The set of attributes every point past the most sets a metric keeps
    /// is counted under.
    fn overflow(&self) -> Vec<Attribute> {
        self.attributes(vec![(OVERFLOW.to_owned(), Value::Bool(true))])
    }
}

/// What an instrument keeps its values through: its meter, and its name.
#[derive(Clone)]
struct Handle {
    meter: Arc<MeterInner>,
    name: String,
}

impl Handle {
    /// Changes what the instrument holds of `told`, as `change` says, where
    /// it has room for the set, and of the set that says it overflowed
    /// where it has none.
    fn record(&self, told: Vec<(String, Value)>, change: impl FnOnce(&mut Shape, Vec<Attribute>)) {
        let attributes = self.meter.attributes(told);
        let mut kept = self.meter.kept();
        let Some(instrument) = kept
            .instruments
            .iter_mut()
            .find(|held| held.name == self.name)
        else {
            return;
        };
        let most = self.meter.limits.most_series();
        let held = instrument.shape.holds(&attributes);
        let attributes = if held || instrument.shape.series() < most.saturating_sub(1) {
            attributes
        } else {
            self.meter.overflow()
        };
        change(&mut instrument.shape, attributes);
    }
}

impl Shape {
    /// How many sets of attributes it holds.
    fn series(&self) -> usize {
        match self {
            Self::Counter(series) => series.len(),
            Self::Histogram { series, .. } => series.len(),
        }
    }

    /// Whether it holds the set `attributes`.
    fn holds(&self, attributes: &[Attribute]) -> bool {
        match self {
            Self::Counter(series) => series.iter().any(|held| held.attributes == attributes),
            Self::Histogram { series, .. } => {
                series.iter().any(|held| held.attributes == attributes)
            }
        }
    }
}

/// The series of `attributes` among `series`, added holding `empty` where
/// there is none.
fn series_of<'s, T: Clone>(
    series: &'s mut Vec<Series<T>>,
    attributes: Vec<Attribute>,
    empty: &T,
) -> Option<&'s mut Series<T>> {
    let place = if let Some(place) = series.iter().position(|held| held.attributes == attributes) {
        place
    } else {
        series.push(Series {
            attributes,
            whole: empty.clone(),
            since: None,
        });
        series.len().saturating_sub(1)
    };
    series.get_mut(place)
}

/// Each of `series` as it is read: everything so far, or, where `delta`,
/// what came since it was last read, which reading takes.
fn read<T: Clone>(
    series: &mut [Series<T>],
    delta: bool,
) -> impl Iterator<Item = (Vec<Attribute>, T)> + '_ {
    series.iter_mut().filter_map(move |series| {
        let value = if delta {
            series.since.take()?
        } else {
            series.whole.clone()
        };
        Some((series.attributes.clone(), value))
    })
}

/// A sum that only ever grows, told by its attributes: as many requests
/// answered, as many bytes sent.
///
/// Cloning one is cheap; each clone counts into the same sum.
#[derive(Clone)]
pub struct Counter(Handle);

impl Counter {
    /// Adds `value` to the sum of the set `attributes`, each passed through
    /// the meter's redactor.
    pub fn add<K, V>(&self, value: u64, attributes: impl IntoIterator<Item = (K, V)>)
    where
        K: Into<String>,
        V: Into<Value>,
    {
        let told = told(attributes);
        self.0.record(told, |shape, attributes| {
            if let Shape::Counter(series) = shape
                && let Some(series) = series_of(series, attributes, &0)
            {
                series.whole = series.whole.saturating_add(value);
                series.since = Some(series.since.unwrap_or(0).saturating_add(value));
            }
        });
    }
}

/// Its name: what it counted is its meter's.
impl fmt::Debug for Counter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Counter").field(&self.0.name).finish()
    }
}

/// What is measured of each piece of work, told by its attributes, in
/// buckets: how long a request took, how large a body was.
///
/// Cloning one is cheap; each clone counts into the same buckets.
#[derive(Clone)]
pub struct Histogram(Handle);

impl Histogram {
    /// Counts `value` in the buckets of the set `attributes`, each passed
    /// through the meter's redactor. A value that is no number, or is
    /// infinite, is none a sum can hold, and is passed over.
    pub fn record<K, V>(&self, value: f64, attributes: impl IntoIterator<Item = (K, V)>)
    where
        K: Into<String>,
        V: Into<Value>,
    {
        if !value.is_finite() {
            return;
        }
        let told = told(attributes);
        self.0.record(told, |shape, attributes| {
            if let Shape::Histogram { bounds, series } = shape {
                let empty = Counted::none(bounds);
                if let Some(series) = series_of(series, attributes, &empty) {
                    series.whole.count(bounds, value);
                    series
                        .since
                        .get_or_insert_with(|| Counted::none(bounds))
                        .count(bounds, value);
                }
            }
        });
    }
}

/// Its name: what it counted is its meter's.
impl fmt::Debug for Histogram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Histogram").field(&self.0.name).finish()
    }
}

/// `attributes` as a list of keys and values.
fn told<K, V>(attributes: impl IntoIterator<Item = (K, V)>) -> Vec<(String, Value)>
where
    K: Into<String>,
    V: Into<Value>,
{
    attributes
        .into_iter()
        .map(|(key, value)| (key.into(), value.into()))
        .collect()
}

/// Points taken from a meter to be sent, which are counted as failed where
/// the send is dropped before the collector answered.
struct Unsettled<'m> {
    meter: &'m Meter,
    records: usize,
}

impl Unsettled<'_> {
    /// The send answered, so what came of it is counted by its answer.
    fn settled(mut self) {
        self.records = 0;
    }
}

impl Drop for Unsettled<'_> {
    fn drop(&mut self) {
        if self.records > 0 {
            self.meter.0.counts().cut(self.records);
        }
    }
}

#[cfg(test)]
mod tests;

//! What a text of metrics holds: families, their samples and exemplars.

use std::fmt;

use crate::Format;

/// What a metric counts, in the words of either format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MetricType {
    /// A number that only grows, until its process starts again.
    Counter,
    /// A number that goes both ways.
    Gauge,
    /// Counts of the values at most each bound, with their sum.
    Histogram,
    /// A histogram whose counts may fall. `OpenMetrics` alone.
    GaugeHistogram,
    /// Quantiles worked out where the values were measured, with their sum
    /// and their count.
    Summary,
    /// Texts that say what a thing is, as labels. `OpenMetrics` alone.
    Info,
    /// Which of several states hold, one sample for each. `OpenMetrics` alone.
    StateSet,
    /// A number whose text does not say.
    Unknown,
}

impl MetricType {
    /// Every type.
    pub const ALL: [Self; 8] = [
        Self::Counter,
        Self::Gauge,
        Self::Histogram,
        Self::GaugeHistogram,
        Self::Summary,
        Self::Info,
        Self::StateSet,
        Self::Unknown,
    ];

    /// The type's name, as `OpenMetrics` and Prometheus' API write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Counter => "counter",
            Self::Gauge => "gauge",
            Self::Histogram => "histogram",
            Self::GaugeHistogram => "gaugehistogram",
            Self::Summary => "summary",
            Self::Info => "info",
            Self::StateSet => "stateset",
            Self::Unknown => "unknown",
        }
    }

    /// The type `format` writes as `word`; none where it has no such type.
    /// The text format writes `untyped` for a type that is not known.
    #[must_use]
    pub fn written(word: &str, format: Format) -> Option<Self> {
        match format {
            Format::Text => match word {
                "counter" => Some(Self::Counter),
                "gauge" => Some(Self::Gauge),
                "histogram" => Some(Self::Histogram),
                "summary" => Some(Self::Summary),
                "untyped" => Some(Self::Unknown),
                _ => None,
            },
            Format::OpenMetrics => Self::ALL.into_iter().find(|kind| kind.name() == word),
        }
    }
}

/// Which of its family's numbers a sample is, told by what follows the
/// family's name in the sample's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Part {
    /// The number itself, under the family's own name: a gauge, a quantile
    /// of a summary, one state of a set.
    Value,
    /// A counter's, `_total`.
    Total,
    /// The values at most the bound its label `le` says, `_bucket`.
    Bucket,
    /// The values added up, `_sum`.
    Sum,
    /// How many values there were, `_count`.
    Count,
    /// When the counting began, in seconds since 1970, `_created`.
    Created,
    /// The number 1 that carries an info metric's labels, `_info`.
    Info,
    /// The sum of a gauge histogram, `_gsum`.
    GaugeSum,
    /// The count of a gauge histogram, `_gcount`.
    GaugeCount,
}

impl Part {
    /// Every part with a suffix.
    pub(crate) const SUFFIXED: [Self; 8] = [
        Self::Total,
        Self::Bucket,
        Self::Sum,
        Self::Count,
        Self::Created,
        Self::Info,
        Self::GaugeSum,
        Self::GaugeCount,
    ];

    /// What follows the family's name in the name of such a sample.
    #[must_use]
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Value => "",
            Self::Total => "_total",
            Self::Bucket => "_bucket",
            Self::Sum => "_sum",
            Self::Count => "_count",
            Self::Created => "_created",
            Self::Info => "_info",
            Self::GaugeSum => "_gsum",
            Self::GaugeCount => "_gcount",
        }
    }

    /// Whether a family of `kind` has such samples in a text of `format`.
    pub(crate) const fn is_of(self, kind: MetricType, format: Format) -> bool {
        use MetricType::{Counter, GaugeHistogram, Histogram, Info, Summary};
        let open = matches!(format, Format::OpenMetrics);
        match self {
            Self::Value => true,
            Self::Total => open && matches!(kind, Counter),
            Self::Bucket => matches!(kind, Histogram) || open && matches!(kind, GaugeHistogram),
            Self::Sum | Self::Count => matches!(kind, Histogram | Summary),
            Self::Created => open && matches!(kind, Counter | Histogram | Summary),
            Self::Info => open && matches!(kind, Info),
            Self::GaugeSum | Self::GaugeCount => open && matches!(kind, GaugeHistogram),
        }
    }
}

/// The number of a sample: a double, or a whole number that a double may
/// not hold, such as a count past two to the fifty-third.
///
/// What is read is always a double, as Prometheus holds every one.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// A double, which may be infinite or no number.
    Double(f64),
    /// A whole number, written out to its last digit.
    Whole(i128),
}

impl Value {
    /// The number as a double: a whole one that no double is becomes the
    /// nearest.
    #[must_use]
    pub fn double(self) -> f64 {
        match self {
            Self::Double(value) => value,
            Self::Whole(value) => i64::try_from(value).map_or_else(
                // Past an `i64` the shortest way that rounds once is its
                // digits, which always read as a double.
                |_| value.to_string().parse().unwrap_or(f64::NAN),
                lunarlight_number::double,
            ),
        }
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Double(value)
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Self::Whole(value.into())
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Whole(value.into())
    }
}

impl From<u64> for Value {
    fn from(value: u64) -> Self {
        Self::Whole(value.into())
    }
}

/// One measured value beside a sample, with what tells where it was
/// measured: the id of a trace. `OpenMetrics` alone.
#[derive(Clone, PartialEq)]
pub struct Exemplar {
    pub(crate) labels: Vec<(String, String)>,
    pub(crate) value: Value,
    pub(crate) at: Option<i64>,
}

impl Exemplar {
    /// The exemplar that is `value`, with no label and no moment.
    #[must_use]
    pub fn new(value: impl Into<Value>) -> Self {
        Self {
            labels: Vec::new(),
            value: value.into(),
            at: None,
        }
    }

    /// The exemplar with the label `name` too.
    #[must_use]
    pub fn label(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.labels.push((name.into(), value.into()));
        self
    }

    /// The exemplar, measured at `milliseconds` since 1970.
    #[must_use]
    pub const fn at(mut self, milliseconds: i64) -> Self {
        self.at = Some(milliseconds);
        self
    }

    /// Its labels, a name and a value each, in the order they are written.
    #[must_use]
    pub fn labels(&self) -> &[(String, String)] {
        &self.labels
    }

    /// The value measured.
    #[must_use]
    pub fn value(&self) -> f64 {
        self.value.double()
    }

    /// When it was measured, in milliseconds since 1970, where it says.
    #[must_use]
    pub const fn measured_at(&self) -> Option<i64> {
        self.at
    }
}

/// One number of a family.
#[derive(Clone, PartialEq)]
pub struct Sample {
    pub(crate) part: Part,
    pub(crate) labels: Vec<(String, String)>,
    pub(crate) value: Value,
    pub(crate) at: Option<i64>,
    pub(crate) exemplar: Option<Exemplar>,
}

impl Sample {
    /// The sample that is `part` of its family and has `value`, with no
    /// label, no moment and no exemplar.
    #[must_use]
    pub fn new(part: Part, value: impl Into<Value>) -> Self {
        Self {
            part,
            labels: Vec::new(),
            value: value.into(),
            at: None,
            exemplar: None,
        }
    }

    /// The sample with the label `name` too.
    #[must_use]
    pub fn label(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.labels.push((name.into(), value.into()));
        self
    }

    /// The sample, measured at `milliseconds` since 1970. A program that is
    /// scraped leaves the moment out, and it is then the scrape's.
    #[must_use]
    pub const fn at(mut self, milliseconds: i64) -> Self {
        self.at = Some(milliseconds);
        self
    }

    /// The sample with `exemplar` beside it.
    #[must_use]
    pub fn exemplar(mut self, exemplar: Exemplar) -> Self {
        self.exemplar = Some(exemplar);
        self
    }

    /// Which of its family's numbers it is.
    #[must_use]
    pub const fn part(&self) -> Part {
        self.part
    }

    /// Its labels, a name and a value each, in the order they are written.
    #[must_use]
    pub fn labels(&self) -> &[(String, String)] {
        &self.labels
    }

    /// Its value.
    #[must_use]
    pub fn value(&self) -> f64 {
        self.value.double()
    }

    /// When it was measured, in milliseconds since 1970, where the text
    /// says.
    #[must_use]
    pub const fn measured_at(&self) -> Option<i64> {
        self.at
    }

    /// The exemplar beside it, where it has one.
    #[must_use]
    pub const fn beside(&self) -> Option<&Exemplar> {
        self.exemplar.as_ref()
    }
}

/// A metric: its name, what it counts, what it is for, and its samples.
#[derive(Clone, PartialEq)]
pub struct Family {
    pub(crate) name: String,
    pub(crate) kind: MetricType,
    pub(crate) help: Option<String>,
    pub(crate) unit: Option<String>,
    pub(crate) samples: Vec<Sample>,
}

impl Family {
    /// The family `name` of `kind`, with no help, no unit and no sample.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: MetricType) -> Self {
        Self {
            name: name.into(),
            kind,
            help: None,
            unit: None,
            samples: Vec::new(),
        }
    }

    /// The family with `help`, what it is for in a sentence.
    #[must_use]
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// The family, counted in `unit`, such as `seconds`. `OpenMetrics` takes
    /// one only where the family's name ends with it, after a `_`.
    #[must_use]
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The family with `sample` after those it has.
    #[must_use]
    pub fn sample(mut self, sample: Sample) -> Self {
        self.samples.push(sample);
        self
    }

    /// Its name: a counter's ends with `_total` where it was read from the
    /// text format, and does not where it was read from `OpenMetrics`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it counts.
    #[must_use]
    pub const fn metric_type(&self) -> MetricType {
        self.kind
    }

    /// What it is for, where the text says.
    #[must_use]
    pub fn described(&self) -> Option<&str> {
        self.help.as_deref()
    }

    /// What it is counted in, where the text says.
    #[must_use]
    pub fn counted_in(&self) -> Option<&str> {
        self.unit.as_deref()
    }

    /// Its samples, in the order they are written.
    #[must_use]
    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// The name `sample` has as a series: the family's, and its part's
    /// suffix.
    #[must_use]
    pub fn series(&self, sample: &Sample) -> String {
        format!("{}{}", self.name, sample.part.suffix())
    }

    /// When the counting behind `sample` began, in milliseconds since 1970:
    /// what the family's [`Part::Created`] sample with the same labels says,
    /// the bound of a bucket and a quantile left out. It looks through the
    /// family's samples each time.
    #[must_use]
    pub fn began(&self, sample: &Sample) -> Option<i64> {
        let same = |created: &&Sample| {
            created.part == Part::Created && beneath(&created.labels).eq(beneath(&sample.labels))
        };
        crate::number::milliseconds(self.samples.iter().find(same)?.value())
    }
}

/// Labels as `Debug` shows them: their names.
struct Names<'l>(&'l [(String, String)]);

impl fmt::Debug for Names<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|label| &label.0))
            .finish()
    }
}

/// The names of its labels, and no value of one, which may be anything the
/// program wrote.
impl fmt::Debug for Exemplar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exemplar")
            .field("labels", &Names(&self.labels))
            .field("value", &self.value)
            .field("at", &self.at)
            .finish()
    }
}

/// The names of its labels, and no value of one.
impl fmt::Debug for Sample {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sample")
            .field("part", &self.part)
            .field("labels", &Names(&self.labels))
            .field("value", &self.value)
            .field("at", &self.at)
            .field("exemplar", &self.exemplar)
            .finish()
    }
}

/// Its name, its type and how many samples it has.
impl fmt::Debug for Family {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Family")
            .field("name", &self.name)
            .field("type", &self.kind)
            .field("samples", &self.samples.len())
            .finish_non_exhaustive()
    }
}

/// The labels that tell one histogram or summary of a family from another.
fn beneath(labels: &[(String, String)]) -> impl Iterator<Item = &(String, String)> {
    labels
        .iter()
        .filter(|(name, _)| name != "le" && name != "quantile")
}

#[cfg(test)]
mod tests;

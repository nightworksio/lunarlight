//! The port samples are read through.

use lunarlight_exposition::MetricType;
use lunarlight_said::Message;

use crate::labels::Labels;
use crate::matcher::Matcher;
use crate::messages;
use crate::meter::Work;

/// The value that says a series has ended: Prometheus' stale marker, a NaN
/// told from every other by its bits.
///
/// A store that keeps scrapes writes it where a series of the last scrape is
/// not in this one, and the engine then finds no sample there rather than
/// the last value for five minutes more.
pub const STALE: f64 = f64::from_bits(0x7ff0_0000_0000_0002);

/// Whether `value` is [`STALE`].
#[must_use]
pub const fn is_stale(value: f64) -> bool {
    value.to_bits() == STALE.to_bits()
}

/// A value and when it was measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// When, in milliseconds since 1970.
    pub at: i64,
    /// The value.
    pub value: f64,
}

/// A series: its labels, and its samples from the oldest on.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    /// Its labels, its metric's name among them as `__name__`.
    pub labels: Labels,
    /// Its samples, each later than the one before it.
    pub samples: Vec<Sample>,
}

/// Which series are asked for, and between which moments.
#[derive(Debug, Clone)]
pub struct Selection {
    pub(crate) matchers: Vec<Matcher>,
    pub(crate) from: i64,
    pub(crate) to: i64,
    pub(crate) most_series: usize,
    pub(crate) most_samples: usize,
    pub(crate) work: Work,
}

impl Selection {
    /// What a series has to match: every one of them. At least one refuses
    /// a series without its label.
    #[must_use]
    pub fn matchers(&self) -> &[Matcher] {
        &self.matchers
    }

    /// Whether a series with `labels` is asked for.
    ///
    /// The regular expressions of a query may read only so much, those of
    /// all its selections together, and this counts what they read. A store
    /// that asks it of its series holds no lock meanwhile that a writer
    /// waits for: the bound is one of minutes, not of moments. One that
    /// hands the matchers on to a database leaves the count to its bounds.
    ///
    /// # Errors
    ///
    /// [`SamplesError::TooMuchWork`] where there is no more to read, for the
    /// store to answer with.
    pub fn selects(&self, labels: &Labels) -> Result<bool, SamplesError> {
        Ok(self.plainly(labels) && self.expressly(labels)?)
    }

    /// Whether a series with `labels` is what the matchers without an
    /// expression ask for, which cost little.
    pub(crate) fn plainly(&self, labels: &Labels) -> bool {
        self.asking(false).all(|matcher| matcher.selects(labels))
    }

    /// Whether a series with `labels` is what the matchers with one ask for.
    ///
    /// # Errors
    ///
    /// As [`selects`](Selection::selects).
    pub(crate) fn expressly(&self, labels: &Labels) -> Result<bool, SamplesError> {
        for matcher in self.asking(true) {
            if !self.work.takes(matcher.work(labels)) {
                return Err(SamplesError::TooMuchWork);
            }
            if !matcher.selects(labels) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The matchers with an expression, or those without.
    fn asking(&self, expression: bool) -> impl Iterator<Item = &Matcher> {
        let matchers = self.matchers.iter();
        matchers.filter(move |matcher| matcher.is_expression() == expression)
    }

    /// The first moment asked for, in milliseconds since 1970.
    #[must_use]
    pub const fn from(&self) -> i64 {
        self.from
    }

    /// The last moment asked for, itself among them.
    #[must_use]
    pub const fn to(&self) -> i64 {
        self.to
    }

    /// The most series to answer with. A store that finds more answers
    /// [`SamplesError::TooManySeries`] before it reads them.
    #[must_use]
    pub const fn most_series(&self) -> usize {
        self.most_series
    }

    /// The most samples to answer with, those of every series together. A
    /// store that finds more answers [`SamplesError::TooManySamples`] before
    /// it reads them.
    #[must_use]
    pub const fn most_samples(&self) -> usize {
        self.most_samples
    }
}

/// What a store knows of a metric.
///
/// Open to what Prometheus may come to tell of a metric, so a store outside
/// this crate builds one through [`Metadata::new`] and the fields stay its
/// to read.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Metadata {
    /// The metric's name.
    pub metric: String,
    /// What it counts.
    pub metric_type: MetricType,
    /// What it is for.
    pub help: String,
    /// What it is counted in.
    pub unit: String,
}

impl Metadata {
    /// What is known of the metric `metric` of the type `metric_type`: no
    /// help and no unit, as of a scrape that writes neither.
    /// [`with_help`](Self::with_help) and [`with_unit`](Self::with_unit)
    /// give them.
    #[must_use]
    pub fn new(metric: impl Into<String>, metric_type: MetricType) -> Self {
        Self {
            metric: metric.into(),
            metric_type,
            help: String::new(),
            unit: String::new(),
        }
    }

    /// The same, with `help` as what the metric is for.
    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = help.into();
        self
    }

    /// The same, with `unit` as what it is counted in.
    #[must_use]
    pub fn with_unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }
}

/// Why a store did not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SamplesError {
    /// More series match than were asked for.
    TooManySeries,
    /// More samples match than were asked for.
    TooManySamples,
    /// The expressions asked for read more than they may.
    TooMuchWork,
    /// The store could not be reached, and may be later.
    Unavailable,
    /// The store failed, or holds what it cannot read.
    Failed,
}

impl SamplesError {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::TooManySeries => "too_many_series",
            Self::TooManySamples => "too_many_samples",
            Self::TooMuchWork => "too_much_work",
            Self::Unavailable => "unavailable",
            Self::Failed => "failed",
        }
    }
}

impl SamplesError {
    pub(crate) const fn message(self) -> Message<'static> {
        match self {
            Self::TooManySeries => messages::samples_too_many_series(),
            Self::TooManySamples => messages::samples_too_many_samples(),
            Self::TooMuchWork => messages::samples_too_much_work(),
            Self::Unavailable => messages::samples_unavailable(),
            Self::Failed => messages::samples_failed(),
        }
    }
}

lunarlight_said::says!(SamplesError);

impl std::error::Error for SamplesError {}

lunarlight_port::port! {
    /// Where samples are kept: a database, a file, or the memory of a
    /// program that scrapes a few others.
    ///
    /// A query asks for each of its selectors at once, for every moment any
    /// step needs, and works the answer out from what it was handed.
    pub trait Samples: Sync {
        /// Every series that `selection` selects, with its samples from
        /// [`Selection::from`] to [`Selection::to`], each series once and in
        /// any order. A series with no sample there is left out.
        ///
        /// # Errors
        ///
        /// Where the store cannot answer, or has more than is asked for.
        fn select(&self, selection: Selection) -> impl Future<Output = Result<Vec<Series>, SamplesError>> + Send => select_boxed;

        /// The labels of each series that `selection` selects and that has a
        /// sample between its moments, each once and in any order. An empty
        /// list of matchers selects every series.
        ///
        /// # Errors
        ///
        /// As [`select`](Samples::select).
        fn series(&self, selection: Selection) -> impl Future<Output = Result<Vec<Labels>, SamplesError>> + Send => series_boxed;

        /// What is known of the metric `name`, or of every metric where it is
        /// none: at most `most` answers, those of one metric together and
        /// the metrics in the order of their names.
        ///
        /// # Errors
        ///
        /// Where the store cannot answer.
        fn metadata(&self, name: Option<String>, most: usize) -> impl Future<Output = Result<Vec<Metadata>, SamplesError>> + Send => metadata_boxed;
    }

    /// [`Samples`] as a trait object: every `Samples` is one.
    pub trait DynSamples;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_is_built_from_its_name_and_type_and_told_its_help_and_unit() {
        let told = |help: &str, unit: &str| Metadata {
            metric: "up".to_owned(),
            metric_type: MetricType::Gauge,
            help: help.to_owned(),
            unit: unit.to_owned(),
        };
        let bare = Metadata::new("up", MetricType::Gauge);
        assert_eq!(bare, told("", ""));
        assert_eq!(bare.clone().with_help("why"), told("why", ""));
        assert_eq!(bare.with_unit("seconds"), told("", "seconds"));
    }

    #[test]
    fn a_stale_marker_is_told_from_every_other_nan() {
        assert!(is_stale(STALE));
        assert!(STALE.is_nan());
        assert!(!is_stale(f64::NAN));
        assert!(!is_stale(0.0));
    }

    #[test]
    fn a_selection_counts_what_its_expressions_read_and_no_more() {
        let query = crate::Query::parse("up{job=~\"a.*\",zone=~\"b|\"}", crate::Limits::new());
        let selection = |work| Selection {
            matchers: query.as_ref().unwrap().matchers().unwrap().to_vec(),
            from: 0,
            to: 0,
            most_series: 1,
            most_samples: 1,
            work: Work::new(work),
        };
        let up = |job: &str| Labels::new([("__name__", "up"), ("job", job)]);
        // Three bytes and one, and one for a zone it has none of.
        let asked = selection(5);
        let names: Vec<&str> = asked.matchers().iter().map(Matcher::name).collect();
        assert_eq!(names, ["job", "zone", "__name__"]);
        assert_eq!(asked.selects(&up("abc")), Ok(true));
        assert_eq!(asked.selects(&up("abc")), Err(SamplesError::TooMuchWork));
        assert_eq!(
            selection(4).selects(&up("abc")),
            Err(SamplesError::TooMuchWork)
        );
        // The first that is not what is asked for is the last that is read,
        // and nothing is read of another metric's.
        assert_eq!(selection(4).selects(&up("bcd")), Ok(false));
        let down = Labels::new([("__name__", "down"), ("job", "abc")]);
        assert_eq!(selection(0).selects(&down), Ok(false));
    }

    #[test]
    fn each_failure_has_its_name_and_its_sentence() {
        for (error, kind, said) in [
            (
                SamplesError::TooManySeries,
                "too_many_series",
                "more series match than the query may read",
            ),
            (
                SamplesError::TooManySamples,
                "too_many_samples",
                "more samples match than the query may read",
            ),
            (
                SamplesError::TooMuchWork,
                "too_much_work",
                "the query's regular expressions read more than they may",
            ),
            (
                SamplesError::Unavailable,
                "unavailable",
                "the samples cannot be reached",
            ),
            (
                SamplesError::Failed,
                "failed",
                "the samples could not be read",
            ),
        ] {
            assert_eq!((error.kind(), error.to_string().as_str()), (kind, said));
        }
    }
}

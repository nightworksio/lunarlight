//! A store in memory, for a small program and for tests.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::future::{Future, ready};
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use lunarlight_exposition::Family;

use crate::labels::{Labels, NAME};
use crate::samples::{Metadata, STALE, Sample, Samples, SamplesError, Selection, Series, is_stale};

/// How long after a scrape a sample of it may say it was measured, in
/// milliseconds: ten minutes, as Prometheus has it for a clock that is ahead.
const MOST_AHEAD: i64 = 10 * 60 * 1000;

/// How much a [`Memory`] keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MemoryLimits {
    series: usize,
    target: usize,
    samples: usize,
    label_bytes: usize,
}

impl MemoryLimits {
    /// The store's own limits: 10 000 series of 1 000 samples each, which is
    /// four hours of a scrape every fifteen seconds, 2 000 of the series of
    /// one target, and 4 KiB of labels for a series and of text for a metric.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            series: 10_000,
            target: 2_000,
            samples: 1_000,
            label_bytes: 4 * 1024,
        }
    }

    /// The same limits, with at most `series` series, and what is known of
    /// as many metrics.
    #[must_use]
    pub const fn series(mut self, series: usize) -> Self {
        self.series = series;
        self
    }

    /// The same limits, with at most `target` of the series that one target
    /// named first, and what is known of as many metrics that it did: the
    /// share of the store one target may fill. Those that have ended are
    /// among them until [`Memory::forget`] lets go of them.
    ///
    /// No target takes the room of another where the store has as many
    /// series as all their shares.
    ///
    /// # Your own number
    ///
    /// The 2 000 it starts with are a guess: a fifth of the store, for a
    /// program that tells of itself and of the machine it is on. To find
    /// yours, set it as high as the store's own, scrape for twice as long as
    /// you keep samples and through a restart or two of what you scrape, and
    /// read [`Memory::shares`]. Set some more than the largest share of a
    /// target that behaves; one that grows with every scrape is what the
    /// bound is for. Read them again where a target is refused.
    #[must_use]
    pub const fn target(mut self, target: usize) -> Self {
        self.target = target;
        self
    }

    /// The same limits, with at most `samples` samples of each series. The
    /// oldest makes room for the next.
    #[must_use]
    pub const fn samples(mut self, samples: usize) -> Self {
        self.samples = samples;
        self
    }

    /// The same limits, with at most `label_bytes` bytes of labels for each
    /// series, and of a metric's help.
    #[must_use]
    pub const fn label_bytes(mut self, label_bytes: usize) -> Self {
        self.label_bytes = label_bytes;
        self
    }

    /// The most series.
    #[must_use]
    pub const fn most_series(self) -> usize {
        self.series
    }

    /// The most series of one target.
    #[must_use]
    pub const fn most_target(self) -> usize {
        self.target
    }

    /// The most samples of a series.
    #[must_use]
    pub const fn most_samples(self) -> usize {
        self.samples
    }

    /// The most bytes of labels of a series.
    #[must_use]
    pub const fn most_label_bytes(self) -> usize {
        self.label_bytes
    }
}

impl Default for MemoryLimits {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a [`Memory`] did not keep what it was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MemoryError {
    /// There is no room for another series.
    Full {
        /// The most series there are.
        most: usize,
    },
    /// The target has named as many series as one target may.
    TargetFull {
        /// The most series of one target.
        most: usize,
    },
    /// The labels of a series are longer than is kept.
    TooLong {
        /// The most bytes kept.
        most: usize,
    },
    /// The series has a sample as late as this one, or later.
    TooLate,
}

impl MemoryError {
    /// The kind's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Full { .. } => "full",
            Self::TargetFull { .. } => "target_full",
            Self::TooLong { .. } => "too_long",
            Self::TooLate => "too_late",
        }
    }
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full { most } => write!(f, "there is room for {most} series and no more"),
            Self::TargetFull { most } => {
                write!(
                    f,
                    "there is room for {most} series of one target and no more"
                )
            }
            Self::TooLong { most } => {
                write!(f, "the labels of a series are longer than {most} bytes")
            }
            Self::TooLate => f.write_str("the series has a sample as late as this one"),
        }
    }
}

impl std::error::Error for MemoryError {}

/// The samples of a series, shared with whoever reads them: a sample that is
/// kept meanwhile goes into a copy, and what is read stays as it was.
type Kept = Arc<VecDeque<Sample>>;

/// What a store holds.
#[derive(Default)]
struct Held {
    series: BTreeMap<Labels, Kept>,
    metadata: BTreeMap<String, Metadata>,
    /// What each target brought, by the target's own labels.
    targets: BTreeMap<Labels, Target>,
}

/// What a target brought to a store.
#[derive(Default)]
struct Target {
    /// The series of its last scrape.
    last: BTreeSet<Labels>,
    /// Those of the store that it named first, whether they have ended or
    /// not.
    series: BTreeSet<Labels>,
    /// The metrics that it was the first to say something of.
    metrics: BTreeSet<String>,
}

impl Target {
    /// Whether the store holds nothing it brought.
    fn is_empty(&self) -> bool {
        self.last.is_empty() && self.series.is_empty() && self.metrics.is_empty()
    }
}

/// Samples in memory, bounded, behind the [`Samples`] port.
///
/// It is handed a sample with [`record`](Memory::record) or a whole scrape
/// with [`scrape`](Memory::scrape), and keeps the newest of each series.
/// Nothing outlives it.
///
/// # When a target is full
///
/// A series that has ended takes as much room as another until
/// [`forget`](Memory::forget) lets go of it, so call that as often as you
/// scrape. A target that names new series in each scrape, as one does that
/// puts the number of a request in a label, comes to the end of its own
/// share, [`MemoryLimits::target`], and [`scrape`](Memory::scrape) then
/// answers [`MemoryError::TargetFull`] for the whole of it. No other target
/// is refused for it.
///
/// Say once which target it is, and tell the store that it is
/// [`lost`](Memory::lost) for as long, so that nothing it said is taken for
/// new. Whoever runs it drops the label whose values never repeat, or you
/// raise the limit where it only has much to say. It is taken again by
/// itself once enough of its series are old enough to be let go of.
///
/// ```
/// use lunarlight_exposition::{Family, MetricType, Part, Sample};
/// use lunarlight_promql::{Labels, Memory, MemoryLimits};
///
/// let store = Memory::new(MemoryLimits::new());
/// let jobs = Family::new("jobs", MetricType::Counter).sample(Sample::new(Part::Total, 3));
/// let target = Labels::new([("job", "worker"), ("instance", "a:9090")]);
/// assert_eq!(store.scrape(&target, &[jobs], 15_000), Ok(1));
/// ```
pub struct Memory {
    limits: MemoryLimits,
    held: Mutex<Held>,
}

/// How many series it holds, and none of them.
impl fmt::Debug for Memory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Memory")
            .field("limits", &self.limits)
            .field("series", &self.held().series.len())
            .finish_non_exhaustive()
    }
}

impl Memory {
    /// An empty store that keeps as much as `limits` let it.
    #[must_use]
    pub fn new(limits: MemoryLimits) -> Self {
        Self {
            limits,
            held: Mutex::default(),
        }
    }

    /// What it holds. A thread that panicked with it left it whole, since
    /// nothing is half done between two calls.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps the value `value` of the series `labels` at the moment `at`, in
    /// milliseconds since 1970. The same sample twice is one.
    ///
    /// It is of no target, and takes from the room of all of them.
    ///
    /// # Errors
    ///
    /// Where the series is a new one and there is no room for it, its labels
    /// are too long, or it has a later sample.
    pub fn record(&self, labels: &Labels, at: i64, value: f64) -> Result<(), MemoryError> {
        let mut held = self.held();
        let new = self.unheld(&held, std::iter::once(labels))?;
        self.room(&held, new)?;
        held.keep(labels, Sample { at, value }, self.limits.samples)
    }

    /// Keeps the samples of `families`, which were read from `target` at the
    /// moment `at`, and answers how many series they are of.
    ///
    /// Each series has the labels of `target` too, as `job` and `instance`
    /// are. A label of its own with one of those names is kept as
    /// `exported_job`, as Prometheus keeps it. A series that the last scrape
    /// of the target had and this one has not is marked as ended.
    ///
    /// A sample that says when it was measured is kept at that moment, and
    /// left out where its series has a later one, or where that is more than
    /// ten minutes after `at`: nothing the series says until then would be
    /// kept, and nothing would let go of it.
    ///
    /// # Errors
    ///
    /// As [`record`](Memory::record), or where the target has named as many
    /// series as one may, and nothing of the scrape is then kept.
    pub fn scrape(
        &self,
        target: &Labels,
        families: &[Family],
        at: i64,
    ) -> Result<usize, MemoryError> {
        let mut read: BTreeMap<Labels, Sample> = BTreeMap::new();
        let mut followed = BTreeSet::new();
        for family in families {
            for sample in family.samples() {
                let ahead = |measured| measured > at.saturating_add(MOST_AHEAD);
                if sample.measured_at().is_some_and(ahead) {
                    continue;
                }
                let labels = targeted(&family.series(sample), sample.labels(), target);
                if sample.measured_at().is_none() {
                    followed.insert(labels.clone());
                }
                let at = sample.measured_at().unwrap_or(at);
                let value = sample.value();
                read.insert(labels, Sample { at, value });
            }
        }
        let mut held = self.held();
        self.short(target)?;
        let new = self.unheld(&held, read.keys())?;
        let most = self.limits.target;
        let named = held
            .targets
            .get(target)
            .map_or(0, |target| target.series.len());
        if named.saturating_add(new) > most {
            return Err(MemoryError::TargetFull { most });
        }
        self.room(&held, new)?;
        let late = |labels: &Labels| held.last(labels).is_some_and(|last| last.at >= at);
        if followed.iter().any(late) {
            return Err(MemoryError::TooLate);
        }
        let mut own = held.targets.remove(target).unwrap_or_default();
        for (labels, sample) in &read {
            if !held.series.contains_key(labels) {
                own.series.insert(labels.clone());
            }
            // Each fits, and one that is late says when it was measured.
            let _late = held.keep(labels, *sample, self.limits.samples);
        }
        for family in families {
            held.describe(family, self.limits, &mut own.metrics);
        }
        for labels in own.last.difference(&followed) {
            held.end(labels, at);
        }
        own.last = followed;
        // A target that brought nothing is not kept, or there would be no end
        // to how many there are.
        if !own.is_empty() {
            held.targets.insert(target.clone(), own);
        }
        Ok(read.len())
    }

    /// Marks every series of the last scrape of `target` as ended at the
    /// moment `at`, as Prometheus does where a target cannot be read.
    pub fn lost(&self, target: &Labels, at: i64) {
        let mut held = self.held();
        let own = held.targets.get_mut(target);
        let last = own.map(|own| mem::take(&mut own.last));
        for labels in last.iter().flatten() {
            held.end(labels, at);
        }
    }

    /// How many series it holds that each target named first, by the
    /// target's own labels and in their order: what
    /// [`MemoryLimits::target`] bounds, those that have ended among them.
    #[must_use]
    pub fn shares(&self) -> Vec<(Labels, usize)> {
        let held = self.held();
        let targets = held.targets.iter();
        targets
            .map(|(target, own)| (target.clone(), own.series.len()))
            .collect()
    }

    /// Lets go of every sample before the moment `before`, and of each
    /// series that then has none, which makes room for others and for its
    /// target: of what is known of its metric where no other series is of
    /// it, and of its target where that has nothing else.
    pub fn forget(&self, before: i64) {
        let mut held = self.held();
        let Held {
            series,
            metadata,
            targets,
        } = &mut *held;
        series.retain(|_, samples| {
            Arc::make_mut(samples).retain(|sample| sample.at >= before);
            // An ended series of which only the end is left says nothing.
            samples.iter().any(|sample| !is_stale(sample.value))
        });
        let named: BTreeSet<&str> = series.keys().map(Labels::metric).collect();
        // A series has the name of its metric, or one that goes on from it,
        // as `_bucket` does.
        metadata.retain(|metric, _| {
            let next = named.range::<&str, _>(metric.as_str()..).next();
            next.is_some_and(|name| name.starts_with(metric.as_str()))
        });
        targets.retain(|_, own| {
            own.last.retain(|labels| series.contains_key(labels));
            own.series.retain(|labels| series.contains_key(labels));
            own.metrics.retain(|metric| metadata.contains_key(metric));
            !own.is_empty()
        });
    }

    /// That `labels` are no longer than is kept.
    fn short(&self, labels: &Labels) -> Result<(), MemoryError> {
        let most = self.limits.label_bytes;
        if labels.bytes() > most {
            return Err(MemoryError::TooLong { most });
        }
        Ok(())
    }

    /// How many of `labels` are of a series `held` does not have, each being
    /// no longer than is kept.
    fn unheld<'l>(
        &self,
        held: &Held,
        labels: impl Iterator<Item = &'l Labels>,
    ) -> Result<usize, MemoryError> {
        let mut new = 0_usize;
        for labels in labels {
            self.short(labels)?;
            if !held.series.contains_key(labels) {
                new = new.saturating_add(1);
            }
        }
        Ok(new)
    }

    /// That `held` has room for `new` more series.
    fn room(&self, held: &Held, new: usize) -> Result<(), MemoryError> {
        let most = self.limits.series;
        if held.series.len().saturating_add(new) > most {
            return Err(MemoryError::Full { most });
        }
        Ok(())
    }

    /// The series `selection` may select, each as it is at this moment: what
    /// it asks with an expression is asked once the store is free again, as
    /// it may take as long as a query may.
    fn asked(&self, selection: &Selection) -> Vec<(Labels, Kept)> {
        let held = self.held();
        let found = held.series.iter();
        found
            .filter(|(labels, _)| selection.plainly(labels))
            .map(|(labels, samples)| (labels.clone(), Arc::clone(samples)))
            .collect()
    }

    /// Each series `selection` selects, with those of its samples that are
    /// asked for, counted before one is copied.
    fn selected(&self, selection: &Selection) -> Result<Vec<Series>, SamplesError> {
        let mut found = Vec::new();
        let mut count = 0_usize;
        for (labels, samples) in self.asked(selection) {
            let first = samples.partition_point(|sample| sample.at < selection.from());
            let past = samples.partition_point(|sample| sample.at <= selection.to());
            let many = past.saturating_sub(first);
            if many == 0 || !selection.expressly(&labels)? {
                continue;
            }
            count = count.saturating_add(many);
            if found.len() >= selection.most_series() {
                return Err(SamplesError::TooManySeries);
            }
            if count > selection.most_samples() {
                return Err(SamplesError::TooManySamples);
            }
            found.push((labels, samples, first, many));
        }
        Ok(found
            .into_iter()
            .map(|(labels, samples, first, many)| Series {
                labels,
                samples: samples.iter().skip(first).take(many).copied().collect(),
            })
            .collect())
    }

    /// The labels of each series `selection` selects that has a sample then.
    fn listed(&self, selection: &Selection) -> Result<Vec<Labels>, SamplesError> {
        let mut found = Vec::new();
        for (labels, samples) in self.asked(selection) {
            let first = samples.partition_point(|sample| sample.at < selection.from());
            let within = samples
                .get(first)
                .is_some_and(|sample| sample.at <= selection.to());
            if !within || !selection.expressly(&labels)? {
                continue;
            }
            if found.len() >= selection.most_series() {
                return Err(SamplesError::TooManySeries);
            }
            found.push(labels);
        }
        Ok(found)
    }
}

impl Held {
    /// The last sample of the series `labels`.
    fn last(&self, labels: &Labels) -> Option<&Sample> {
        self.series.get(labels)?.back()
    }

    /// Keeps `sample` of the series `labels`, and at most `most` of them.
    fn keep(&mut self, labels: &Labels, sample: Sample, most: usize) -> Result<(), MemoryError> {
        if let Some(last) = self.last(labels) {
            if last.at == sample.at && last.value.to_bits() == sample.value.to_bits() {
                return Ok(());
            }
            if last.at >= sample.at {
                return Err(MemoryError::TooLate);
            }
        }
        let samples = Arc::make_mut(self.series.entry(labels.clone()).or_default());
        while samples.len() >= most.max(1) && samples.pop_front().is_some() {}
        samples.push_back(sample);
        Ok(())
    }

    /// Marks the series `labels` as ended at `at`, where it has not
    /// ended and has no sample as late.
    fn end(&mut self, labels: &Labels, at: i64) {
        if let Some(samples) = self.series.get_mut(labels)
            && let Some(last) = samples.back()
            && last.at < at
            && !is_stale(last.value)
        {
            Arc::make_mut(samples).push_back(Sample { at, value: STALE });
        }
    }

    /// Keeps what `family` says of its metric, where there is room for it,
    /// `own` being the metrics its target was the first to say something of.
    fn describe(&mut self, family: &Family, limits: MemoryLimits, own: &mut BTreeSet<String>) {
        let name = family.name();
        let help = family.described().unwrap_or_default();
        let known = self.metadata.contains_key(name);
        let room = self.metadata.len() < limits.series && own.len() < limits.target;
        let short = name.len().saturating_add(help.len()) <= limits.label_bytes;
        if short && (known || room) {
            if !known {
                own.insert(name.to_owned());
            }
            self.metadata.insert(
                name.to_owned(),
                Metadata {
                    metric: name.to_owned(),
                    metric_type: family.metric_type(),
                    help: help.to_owned(),
                    unit: family.counted_in().unwrap_or_default().to_owned(),
                },
            );
        }
    }
}

/// The labels of the series `name` with `own` labels, read from `target`.
fn targeted(name: &str, own: &[(String, String)], target: &Labels) -> Labels {
    let own: BTreeMap<&str, &str> = own
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let taken = |name: &str| !target.get(name).is_empty();
    // One of so many names is free, since that is how many there are.
    let names = own.len().saturating_add(target.iter().count());
    let renamed = own.iter().map(|(name, value)| {
        let renamed = if taken(name) {
            (1..=names.saturating_add(1))
                .map(|times| format!("{}{name}", "exported_".repeat(times)))
                .find(|name| !taken(name) && !own.contains_key(name.as_str()))
                .unwrap_or_default()
        } else {
            (*name).to_owned()
        };
        (renamed, (*value).to_owned())
    });
    let given = target
        .iter()
        .chain([(NAME, name)])
        .map(|(name, value)| (name.to_owned(), value.to_owned()));
    Labels::new(renamed.chain(given))
}

impl Samples for Memory {
    fn select(
        &self,
        selection: Selection,
    ) -> impl Future<Output = Result<Vec<Series>, SamplesError>> + Send {
        ready(self.selected(&selection))
    }

    fn series(
        &self,
        selection: Selection,
    ) -> impl Future<Output = Result<Vec<Labels>, SamplesError>> + Send {
        ready(self.listed(&selection))
    }

    fn metadata(
        &self,
        name: Option<String>,
        most: usize,
    ) -> impl Future<Output = Result<Vec<Metadata>, SamplesError>> + Send {
        let held = self.held();
        let found: Vec<Metadata> = held
            .metadata
            .values()
            .filter(|known| name.as_ref().is_none_or(|name| *name == known.metric))
            .take(most)
            .cloned()
            .collect();
        ready(Ok(found))
    }
}

#[cfg(test)]
mod tests;

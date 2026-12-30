//! Series that a test gives, selected from as a store of metrics does.

use std::time::Duration;

use lunarlight_promql::{Labels, Metadata, Sample, Samples, SamplesError, Selection, Series};

use crate::StoppedTimer;
use crate::awaited::awaited;
use crate::held::Held;
use crate::when::When;

/// A [`Samples`] of the series and the metadata a test gave it, in the order
/// it gave them.
///
/// It keeps to the bounds of a [`Selection`] as the port has a store do, or
/// passes over them where the test says so. It can be told to fail, to answer
/// late on a [`StoppedTimer`], or never to answer, and it keeps every selection
/// it was asked for.
///
/// ```
/// use lunarlight_promql::{Engine, Labels, Limits, Query, Sample, Series, Value};
/// use lunarlight_testkit::{StoppedClock, FakeSamples, answered};
///
/// let up = Series {
///     labels: Labels::new([("__name__", "up"), ("job", "api")]),
///     samples: vec![Sample { at: 0, value: 1.0 }],
/// };
/// let engine = Engine::new(FakeSamples::default().with(up), StoppedClock::default());
/// let query = Query::parse("up", Limits::new()).unwrap();
/// let answer = answered(engine.instant(&query, 0)).unwrap().unwrap();
/// assert!(matches!(answer.value, Value::Vector(vector) if vector.len() == 1));
/// assert_eq!(engine.samples().asked().len(), 1);
/// ```
#[derive(Debug, Default)]
pub struct FakeSamples(Held<Kept>);

#[derive(Default)]
struct Kept {
    series: Vec<Series>,
    metadata: Vec<Metadata>,
    unbounded: bool,
    fails: Option<SamplesError>,
    /// When it answers; none is at once.
    when: Option<When>,
    asked: Vec<Selection>,
}

impl FakeSamples {
    /// The store, with `series` after those it has. Its samples are in the
    /// order of their moments, as the port has them.
    #[must_use]
    pub fn with(self, series: Series) -> Self {
        self.0.lock().series.push(series);
        self
    }

    /// The store, which knows `metadata` of a metric too.
    #[must_use]
    pub fn with_metadata(self, metadata: Metadata) -> Self {
        self.0.lock().metadata.push(metadata);
        self
    }

    /// The store, which answers with all it finds, however much more that is
    /// than it was asked for: what whoever asks has to notice.
    #[must_use]
    pub fn unbounded(self) -> Self {
        self.0.lock().unbounded = true;
        self
    }

    /// The store, whose every answer comes once `timer` has waited `after`.
    #[must_use]
    pub fn late(self, after: Duration, timer: &StoppedTimer) -> Self {
        self.0.lock().when = Some(When::After(after, timer.clone()));
        self
    }

    /// The store, which never answers: what a caller's own deadline is
    /// tested against.
    #[must_use]
    pub fn silent(self) -> Self {
        self.0.lock().when = Some(When::Never);
        self
    }

    /// Fails the next question, whichever it is, with `error`.
    pub fn fail_next(&self, error: SamplesError) {
        self.0.lock().fails = Some(error);
    }

    /// Every selection it was asked for, in order, those it failed among
    /// them.
    #[must_use]
    pub fn asked(&self) -> Vec<Selection> {
        self.0.lock().asked.clone()
    }

    /// What `found` finds, or the failure it was told of, and when that comes.
    fn answer<T>(
        &self,
        asked: Option<&Selection>,
        found: impl FnOnce(&Kept) -> Result<T, SamplesError>,
    ) -> (Result<T, SamplesError>, When) {
        let mut held = self.0.lock();
        held.asked.extend(asked.cloned());
        let answer = match held.fails.take() {
            Some(error) => Err(error),
            None => found(&held),
        };
        (answer, held.when.clone().unwrap_or(When::Now))
    }
}

impl Kept {
    /// The series `selection` selects with their samples then, at most as
    /// many as it says and at most `most` samples.
    fn selected(&self, selection: &Selection, most: usize) -> Result<Vec<Series>, SamplesError> {
        let then = selection.from()..=selection.to();
        let mut found = Vec::new();
        let mut count = 0_usize;
        for series in &self.series {
            let samples = series.samples.iter();
            let samples: Vec<Sample> = samples
                .filter(|sample| then.contains(&sample.at))
                .copied()
                .collect();
            if samples.is_empty() || !selection.selects(&series.labels)? {
                continue;
            }
            count = count.saturating_add(samples.len());
            found.push(Series {
                labels: series.labels.clone(),
                samples,
            });
            if self.unbounded {
                continue;
            }
            if found.len() > selection.most_series() {
                return Err(SamplesError::TooManySeries);
            }
            if count > most {
                return Err(SamplesError::TooManySamples);
            }
        }
        Ok(found)
    }

    /// What is known of `name`, or of every metric, in the order of their
    /// names, at most `most`.
    fn known(&self, name: Option<&str>, most: usize) -> Vec<Metadata> {
        let mut known: Vec<Metadata> = self
            .metadata
            .iter()
            .filter(|known| name.is_none_or(|name| name == known.metric))
            .cloned()
            .collect();
        // The sort keeps those of one metric in their order.
        known.sort_by(|one, other| one.metric.cmp(&other.metric));
        if !self.unbounded {
            known.truncate(most);
        }
        known
    }
}

impl Samples for FakeSamples {
    async fn select(&self, selection: Selection) -> Result<Vec<Series>, SamplesError> {
        let most = selection.most_samples();
        let found = |kept: &Kept| kept.selected(&selection, most);
        let (answer, when) = awaited(|| self.answer(Some(&selection), found)).await;
        when.come().await;
        answer
    }

    async fn series(&self, selection: Selection) -> Result<Vec<Labels>, SamplesError> {
        let found = |kept: &Kept| {
            let found = kept.selected(&selection, usize::MAX)?;
            Ok(found.into_iter().map(|series| series.labels).collect())
        };
        let (answer, when) = awaited(|| self.answer(Some(&selection), found)).await;
        when.come().await;
        answer
    }

    async fn metadata(
        &self,
        name: Option<String>,
        most: usize,
    ) -> Result<Vec<Metadata>, SamplesError> {
        let found = |kept: &Kept| Ok(kept.known(name.as_deref(), most));
        let (answer, when) = awaited(|| self.answer(None, found)).await;
        when.come().await;
        answer
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::Poll;

    use lunarlight_exposition::MetricType;
    use lunarlight_promql::{Engine, Limits, Query};

    use super::*;
    use crate::testing::finished;
    use crate::{StoppedClock, answered, poll_once};

    fn up(job: &str) -> Labels {
        Labels::new([("__name__", "up"), ("job", job)])
    }

    /// The series of `job`, measured at each of `moments`.
    fn series(job: &str, moments: &[i64]) -> Series {
        let samples = moments.iter().map(|at| Sample {
            at: *at,
            value: 1.0,
        });
        Series {
            labels: up(job),
            samples: samples.collect(),
        }
    }

    /// What an engine within `limits` asks its store for `query`, over the
    /// three milliseconds up to the fifth.
    fn selection(query: &str, limits: Limits) -> Selection {
        let engine = Engine::new(FakeSamples::default(), StoppedClock::default())
            .limits(limits)
            .lookback(Duration::from_millis(3));
        let query = Query::parse(query, limits).unwrap();
        answered(engine.instant(&query, 5)).unwrap().unwrap();
        engine.samples().asked().remove(0)
    }

    #[test]
    fn it_selects_the_series_of_a_moment_in_the_order_they_were_given() {
        let store = FakeSamples::default()
            .with(series("b", &[2, 3, 5, 6]))
            .with(series("a", &[5]))
            .with(series("late", &[6]))
            .with(series("other", &[5]));
        let asked = selection("up{job!=\"other\"}", Limits::new());
        assert_eq!((asked.from(), asked.to()), (3, 5));
        let found = finished(store.select(asked.clone()));
        assert_eq!(found, Ok(vec![series("b", &[3, 5]), series("a", &[5])]));
        let found = finished(store.series(asked));
        assert_eq!(found, Ok(vec![up("b"), up("a")]));
        assert_eq!(store.asked().len(), 2);
        assert_eq!(format!("{store:?}"), "FakeSamples(..)");
    }

    #[test]
    fn it_keeps_to_what_it_is_asked_for_or_is_told_not_to() {
        let two = || {
            FakeSamples::default()
                .with(series("a", &[4, 5]))
                .with(series("b", &[5]))
        };
        let own = Limits::new();
        for (limits, refused) in [
            (own.series(2).samples(3), None),
            (own.series(1), Some(SamplesError::TooManySeries)),
            (own.samples(2), Some(SamplesError::TooManySamples)),
        ] {
            let asked = selection("up", limits);
            let found = finished(two().select(asked.clone()));
            assert_eq!(found.err(), refused);
            let found = finished(two().unbounded().select(asked));
            assert_eq!(found.map(|found| found.len()), Ok(2));
        }
        // Labels alone hold no samples.
        let listed = |limits| finished(two().series(selection("up", limits)));
        assert_eq!(listed(own.samples(0)), Ok(vec![up("a"), up("b")]));
        assert_eq!(listed(own.series(1)), Err(SamplesError::TooManySeries));
        let much = finished(two().select(selection("up{job=~\"a\"}", own.work(3))));
        assert_eq!(much, Err(SamplesError::TooMuchWork));
    }

    #[test]
    fn it_fails_the_next_question_and_no_other() {
        let store = FakeSamples::default().with(series("a", &[5]));
        let asked = || selection("up", Limits::new());
        let gone = SamplesError::Unavailable;
        store.fail_next(gone);
        assert_eq!(finished(store.select(asked())), Err(gone));
        assert_eq!(finished(store.select(asked())).map(|it| it.len()), Ok(1));
        store.fail_next(gone);
        assert_eq!(finished(store.series(asked())), Err(gone));
        store.fail_next(gone);
        assert_eq!(finished(store.metadata(None, 1)), Err(gone));
        assert_eq!(finished(store.metadata(None, 1)), Ok(Vec::new()));
        assert_eq!(store.asked().len(), 3);
    }

    #[test]
    fn it_answers_late_or_never() {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let after = Duration::from_secs(5);
        let store = FakeSamples::default()
            .with(series("a", &[5]))
            .late(after, &timer);
        let asked = || selection("up", Limits::new());
        {
            let mut listed = pin!(store.series(asked()));
            assert_eq!(poll_once(listed.as_mut()), Poll::Pending);
            clock.advance(after);
            assert_eq!(poll_once(listed.as_mut()), Poll::Ready(Ok(vec![up("a")])));
        }
        assert!(timer.ran(store.select(asked())).unwrap().is_ok());
        assert!(timer.ran(store.metadata(None, 1)).unwrap().is_ok());
        assert_eq!(timer.waits(), [after; 3]);
        let store = store.silent();
        let mut never = pin!(store.metadata(None, 1));
        assert_eq!(poll_once(never.as_mut()), Poll::Pending);
        clock.advance(after);
        assert_eq!(poll_once(never.as_mut()), Poll::Pending);
    }

    #[test]
    fn it_tells_what_it_knows_of_a_metric() {
        let told = |metric: &str, help: &str| Metadata {
            metric: metric.to_owned(),
            metric_type: MetricType::Gauge,
            help: help.to_owned(),
            unit: String::new(),
        };
        let known = [told("b", "1"), told("a", "2"), told("b", "3")];
        let store = known
            .iter()
            .cloned()
            .fold(FakeSamples::default(), FakeSamples::with_metadata);
        let asked = |name: Option<&str>, most| {
            let found = finished(store.metadata(name.map(str::to_owned), most)).unwrap();
            let helps = found.into_iter().map(|it| it.help);
            helps.collect::<Vec<_>>()
        };
        assert_eq!(asked(None, 9), ["2", "1", "3"]);
        assert_eq!(asked(None, 2), ["2", "1"]);
        assert_eq!(asked(Some("b"), 9), ["1", "3"]);
        assert_eq!(asked(Some("c"), 9), Vec::<String>::new());
        let store = store.unbounded();
        assert_eq!(finished(store.metadata(None, 1)).unwrap().len(), 3);
    }
}

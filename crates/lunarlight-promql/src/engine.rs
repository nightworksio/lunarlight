//! A query, and the engine that answers one.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::Clock;

use crate::answer::{Answer, Cost, Value};
use crate::ast::{Expr, Node, Select};
use crate::error::{Error, Kind};
use crate::evaluate::{Evaluator, in_order};
use crate::frame::{Ask, Frame};
use crate::function::Type;
use crate::lex::Fault;
use crate::limits::Limits;
use crate::line::Held;
use crate::matcher::Matcher;
use crate::meter::Meter;
use crate::notes::Notes;
use crate::parse::{Tree, parse};
use crate::samples::{Sample, Samples, SamplesError, Selection, Series, is_stale};

/// A query read and checked, which may be asked any number of times.
#[derive(Clone)]
pub struct Query {
    text: String,
    tree: Tree,
}

impl Query {
    /// `text` read as a query, within `limits`.
    ///
    /// ```
    /// use lunarlight_promql::{Limits, Query};
    ///
    /// let limits = Limits::new();
    /// assert!(Query::parse("sum by (job) (rate(requests_total[5m]))", limits).is_ok());
    ///
    /// let error = Query::parse("rate(requests_total)", limits).unwrap_err();
    /// assert_eq!(error.kind(), "type");
    /// assert_eq!(error.at(), Some(5));
    /// ```
    ///
    /// # Errors
    ///
    /// Where it is no query, or is more than `limits` let be read.
    pub fn parse(text: &str, limits: Limits) -> Result<Self, Error> {
        match parse(text, limits) {
            Ok(tree) => Ok(Self {
                text: text.to_owned(),
                tree,
            }),
            // The query is not kept for the place in it where it is longer
            // than is read.
            Err((kind @ Kind::TooLong { .. }, _)) => Err(Error::whole(kind)),
            Err((kind, at)) => Err(Error::at_byte(kind, text, at)),
        }
    }

    /// The query as it was written.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// What the query is answered with about one moment, by Prometheus' word
    /// for it: `scalar`, `string`, `vector` or `matrix`. Only the first and
    /// the third can be asked over a range.
    #[must_use]
    pub const fn result_type(&self) -> &'static str {
        self.tree.root.gives.name()
    }

    /// What each series has to match, where the query is a selector and
    /// nothing else, as those that `series` and `labels` are asked with are.
    #[must_use]
    pub fn matchers(&self) -> Option<&[Matcher]> {
        match &self.tree.root.node {
            Node::Select(Select {
                matchers,
                moment,
                extended: None,
                ..
            }) if moment.offset.is_none() && moment.pinned.is_none() => Some(matchers),
            _ => None,
        }
    }

    /// The error of `fault` in it.
    fn refused(&self, (kind, at): Fault) -> Error {
        Error::at_byte(kind, &self.text, at)
    }
}

/// How long it is, and not what it says: it may hold a label's value.
impl fmt::Debug for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Query")
            .field("bytes", &self.text.len())
            .finish_non_exhaustive()
    }
}

/// How an engine answers, whatever it answers from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Settings {
    /// How much a query may cost.
    pub(crate) limits: Limits,
    /// How long a sample stands for its series, in milliseconds.
    pub(crate) lookback: i64,
    /// The step of a subquery that does not say, in milliseconds.
    every: i64,
    /// Whether a metric's name is kept until the query is answered.
    delayed: bool,
}

impl Settings {
    /// When a query from `start` to `end` is asked.
    const fn frame(&self, start: i64, end: i64, step: i64) -> Frame {
        Frame {
            start,
            end,
            step,
            lookback: self.lookback,
            every: self.every,
        }
    }

    /// What works a query out from what was `fetched` for it.
    fn evaluator<'q>(
        &self,
        frame: Frame,
        fetched: &'q [Vec<Series>],
        meter: Meter<'q>,
    ) -> Evaluator<'q> {
        Evaluator {
            frame,
            delayed: self.delayed,
            fetched,
            meter,
            notes: Notes::default(),
        }
    }

    /// `value` with what was noted of it and what it cost, where it has no
    /// more series than it may.
    fn answer(
        &self,
        query: &Query,
        value: Value,
        (notes, cost): (Notes, Cost),
    ) -> Result<Answer, Error> {
        let series = match &value {
            Value::Vector(vector) => vector.len(),
            Value::Matrix(matrix) => matrix.len(),
            _ => 0,
        };
        let most = self.limits.most_series();
        if series > most {
            return Err(Error::whole(Kind::TooManySeries { most }));
        }
        let (warnings, infos) = notes.written(&query.text);
        Ok(Answer {
            value,
            warnings,
            infos,
            cost,
        })
    }
}

/// What answers queries, from the samples of a store and by a clock.
#[derive(Debug, Clone)]
pub struct Engine<S, C> {
    samples: S,
    clock: C,
    settings: Settings,
}

/// `duration` in milliseconds, one at least.
fn milliseconds(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis())
        .unwrap_or(i64::MAX)
        .max(1)
}

impl<S: Samples, C: Clock> Engine<S, C> {
    /// An engine over `samples` that tells how long a query takes by
    /// `clock`, with the bounds of [`Limits::new`] and Prometheus' own
    /// settings.
    #[must_use]
    pub fn new(samples: S, clock: C) -> Self {
        Self {
            samples,
            clock,
            settings: Settings {
                limits: Limits::new(),
                lookback: milliseconds(Duration::from_mins(5)),
                every: milliseconds(Duration::from_mins(1)),
                delayed: false,
            },
        }
    }

    /// The same engine, within `limits`.
    #[must_use]
    pub fn limits(mut self, limits: Limits) -> Self {
        self.settings.limits = limits;
        self
    }

    /// The same engine, for which a sample stands for its series until
    /// `lookback` after it was measured: 5 minutes, where it is not said.
    #[must_use]
    pub fn lookback(mut self, lookback: Duration) -> Self {
        self.settings.lookback = milliseconds(lookback);
        self
    }

    /// The same engine, for which a subquery that does not say how far
    /// apart its steps are has them `step` apart: 1 minute, where it is not
    /// said. Prometheus takes the interval its rules are evaluated at.
    #[must_use]
    pub fn subquery_step(mut self, step: Duration) -> Self {
        self.settings.every = milliseconds(step);
        self
    }

    /// The same engine, which keeps a metric's name until the query is
    /// answered where it is `delayed`, and otherwise drops it at once where
    /// a function answers another number than the metric's.
    ///
    /// Prometheus has it as an experiment, off where it is not asked for.
    /// With it `label_replace(rate(x[5m]), …, "__name__", …)` still finds
    /// the name.
    #[must_use]
    pub fn delayed_names(mut self, delayed: bool) -> Self {
        self.settings.delayed = delayed;
        self
    }

    /// What it reads samples from.
    #[must_use]
    pub const fn samples(&self) -> &S {
        &self.samples
    }

    /// What it tells the time by.
    pub(crate) const fn clock(&self) -> &C {
        &self.clock
    }

    /// How it answers.
    pub(crate) const fn settings(&self) -> Settings {
        self.settings
    }

    /// The answer to `query` at the moment `at`, in milliseconds since 1970.
    ///
    /// # Errors
    ///
    /// Where the query cannot be answered, would cost more than it may, or
    /// the store fails.
    pub async fn instant(&self, query: &Query, at: i64) -> Result<Answer, Error> {
        self.instant_by(self.settings, query, at).await
    }

    /// The answer to `query` at the moment `at`, by `settings`.
    pub(crate) async fn instant_by(
        &self,
        settings: Settings,
        query: &Query,
        at: i64,
    ) -> Result<Answer, Error> {
        let frame = settings.frame(at, at, 0);
        let mut meter = Meter::new(&self.clock, settings.limits);
        let fetched = self.fetched(settings, query, frame, &mut meter).await?;
        let mut evaluator = settings.evaluator(frame, &fetched, meter);
        let root = query.tree.root.bare();
        let value = match (&root.node, root.gives) {
            (Node::Text(text), _) => Value::Text(at, text.clone()),
            (_, Type::Matrix) => {
                Value::Matrix(evaluator.matrix(root, at).map_err(|it| query.refused(it))?)
            }
            _ => match evaluator
                .answered(root, &[at])
                .map_err(|it| query.refused(it))?
            {
                Held::Scalar(numbers) => Value::Scalar(Sample {
                    at,
                    value: numbers.first().copied().unwrap_or(f64::NAN),
                }),
                Held::Vector(lines) => Value::Vector(
                    lines
                        .into_iter()
                        .filter_map(|line| {
                            let value = line.at(0)?;
                            Some((line.labels, Sample { at, value }))
                        })
                        .collect(),
                ),
            },
        };
        let cost = evaluator.meter.cost();
        settings.answer(query, value, (evaluator.notes, cost))
    }

    /// The answers to `query` at each moment from `start` to `end`, `step`
    /// apart, all in milliseconds: always a [`Value::Matrix`].
    ///
    /// # Errors
    ///
    /// Where the query answers neither a number nor series, the end is
    /// before the start, the step is not more than none, and as
    /// [`instant`](Engine::instant).
    pub async fn range(
        &self,
        query: &Query,
        start: i64,
        end: i64,
        step: i64,
    ) -> Result<Answer, Error> {
        self.range_by(self.settings, query, (start, end, step))
            .await
    }

    /// The answers to `query` at each moment from the first of three to the
    /// second, the third apart, by `settings`.
    pub(crate) async fn range_by(
        &self,
        settings: Settings,
        query: &Query,
        (start, end, step): (i64, i64, i64),
    ) -> Result<Answer, Error> {
        let root = &query.tree.root;
        if !matches!(root.gives, Type::Scalar | Type::Vector) {
            return Err(query.refused((Kind::Type, root.at)));
        }
        let steps = steps(start, end, step, settings.limits.most_steps()).map_err(Error::whole)?;
        let frame = settings.frame(start, end, step);
        let mut meter = Meter::new(&self.clock, settings.limits);
        let fetched = self.fetched(settings, query, frame, &mut meter).await?;
        let mut evaluator = settings.evaluator(frame, &fetched, meter);
        let held = evaluator
            .answered(root, &steps)
            .map_err(|it| query.refused(it))?;
        let sampled = |values: Vec<Option<f64>>| -> Vec<Sample> {
            steps
                .iter()
                .zip(values)
                .filter_map(|(at, value)| {
                    Some(Sample {
                        at: *at,
                        value: value?,
                    })
                })
                .collect()
        };
        let mut matrix: Vec<Series> = match held {
            Held::Scalar(numbers) => vec![Series {
                labels: crate::Labels::default(),
                samples: sampled(numbers.into_iter().map(Some).collect()),
            }],
            Held::Vector(lines) => lines
                .into_iter()
                .map(|line| Series {
                    labels: line.labels,
                    samples: sampled(line.points),
                })
                .collect(),
        };
        in_order(&mut matrix);
        let cost = evaluator.meter.cost();
        settings.answer(query, Value::Matrix(matrix), (evaluator.notes, cost))
    }

    /// The series of each selector of `query`, by its number, with every
    /// sample any step of `frame` looks at.
    async fn fetched(
        &self,
        settings: Settings,
        query: &Query,
        frame: Frame,
        meter: &mut Meter<'_>,
    ) -> Result<Vec<Vec<Series>>, Error> {
        let root: &Expr = &query.tree.root;
        let mut asks = Vec::with_capacity(query.tree.selectors);
        frame
            .plan(root, frame.start, frame.end, &mut asks)
            .map_err(|it| query.refused(it))?;
        let mut fetched = vec![Vec::new(); query.tree.selectors];
        for ask in asks {
            let (id, at) = (ask.id, ask.at);
            let series = self
                .asked(settings.limits, ask, meter)
                .await
                .map_err(|kind| query.refused((kind, at)))?;
            if let Some(place) = fetched.get_mut(id) {
                *place = series;
            }
        }
        Ok(fetched)
    }

    /// The series `ask` asks the store for, in the order of their labels.
    async fn asked(
        &self,
        limits: Limits,
        ask: Ask,
        meter: &mut Meter<'_>,
    ) -> Result<Vec<Series>, Kind> {
        meter.time()?;
        let most_series = limits.most_series();
        let most_samples = meter.left();
        let selection = Selection {
            matchers: ask.matchers,
            from: ask.from,
            to: ask.to,
            most_series,
            most_samples,
            work: meter.shared(),
        };
        let mut series = self
            .samples
            .select(selection)
            .await
            .map_err(|error| limits.failed(error))?;
        // A store may answer more than it was asked for.
        if series.len() > most_series {
            return Err(limits.failed(SamplesError::TooManySeries));
        }
        let count = series
            .iter()
            .fold(0_usize, |sum, one| sum.saturating_add(one.samples.len()));
        meter.samples(count)?;
        meter.time()?;
        if !ask.ends {
            for one in &mut series {
                one.samples.retain(|sample| !is_stale(sample.value));
            }
        }
        in_order(&mut series);
        Ok(series)
    }
}

/// Every moment from `start` to `end`, `step` apart, at most `most` of them.
fn steps(start: i64, end: i64, step: i64, most: usize) -> Result<Vec<i64>, Kind> {
    let grid = crate::frame::Grid {
        first: start,
        last: end,
        step,
    };
    if step <= 0 || end < start {
        return Err(Kind::Range);
    }
    if grid.count() > most {
        return Err(Kind::TooManySteps { most });
    }
    Ok(grid.moments())
}

#[cfg(test)]
mod tests;

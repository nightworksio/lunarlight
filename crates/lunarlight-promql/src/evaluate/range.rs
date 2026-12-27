//! The functions of a range of samples.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::{Evaluator, alone, at, between};
use crate::ast::{Call, Expr, Extended, Node};
use crate::error::Kind;
use crate::frame::Reference;
use crate::function::{Does, Over, Type};
use crate::labels::Labels;
use crate::lex::Fault;
use crate::line::{Line, merged};
use crate::matcher::Comparison;
use crate::samples::{Sample, Series};
use crate::windows::{Window, over};

/// A series with every sample any step may look at.
pub(super) struct Row<'q> {
    /// Its labels.
    pub(super) labels: Labels,
    /// Whether those that say what the metric is go in the end.
    pub(super) unnamed: bool,
    /// Its samples.
    pub(super) samples: Cow<'q, [Sample]>,
}

/// The series of a range, and which samples each step looks at.
pub(super) struct Ranged<'q> {
    /// The series.
    pub(super) rows: Vec<Row<'q>>,
    /// How long the range is.
    range: i64,
    /// Which moment it ends at.
    reference: Reference,
    /// How the samples outside it are read.
    extended: Option<Extended>,
}

impl Ranged<'_> {
    /// The range of the step at `step`, for a function told `parameter`.
    pub(super) fn window(&self, step: i64, parameter: f64) -> Window {
        let to = self.reference.of(step);
        Window {
            from: to.saturating_sub(self.range),
            to,
            step,
            extended: self.extended,
            parameter,
        }
    }
}

impl<'q> Evaluator<'q> {
    /// The series of the range `expr` is.
    pub(super) fn ranged(&mut self, expr: &Expr, steps: &[i64]) -> Result<Ranged<'q>, Fault> {
        match &expr.node {
            Node::Range(select, range) => {
                let fetched: &'q [Vec<Series>] = self.fetched;
                let rows = fetched
                    .get(select.id)
                    .into_iter()
                    .flatten()
                    .map(|series| Row {
                        labels: series.labels.clone(),
                        unnamed: false,
                        samples: Cow::Borrowed(series.samples.as_slice()),
                    })
                    .collect();
                Ok(Ranged {
                    rows,
                    range: self.frame.length(range, false, expr.at)?,
                    reference: self.frame.reference(&select.moment, expr.at)?,
                    extended: select.extended,
                })
            }
            Node::Subquery(subquery) => {
                let (moments, lines) = self.asked(subquery, expr, steps)?;
                self.meter
                    .grid(lines.len(), moments.len())
                    .map_err(at(expr))?;
                let rows = lines
                    .into_iter()
                    .map(|line| Row {
                        samples: moments
                            .iter()
                            .zip(&line.points)
                            .filter_map(|(at, value)| {
                                Some(Sample {
                                    at: *at,
                                    value: (*value)?,
                                })
                            })
                            .collect(),
                        labels: line.labels,
                        unnamed: line.unnamed,
                    })
                    .collect();
                Ok(Ranged {
                    rows,
                    range: self.frame.length(&subquery.range, false, expr.at)?,
                    reference: self.frame.reference(&subquery.moment, expr.at)?,
                    extended: None,
                })
            }
            _ => Err((Kind::Type, expr.at)),
        }
    }

    /// Those of `samples` in `window`, and where it is extended those before
    /// and after it that are no further than is looked back.
    pub(super) fn around<'s>(&self, samples: &'s [Sample], window: Window) -> &'s [Sample] {
        let lookback = self.frame.lookback;
        let (before, after) = match window.extended {
            None => (0, 0),
            Some(Extended::Anchored) => (lookback, 0),
            Some(Extended::Smoothed) => (lookback, lookback),
        };
        between(
            samples,
            window.from.saturating_sub(before),
            window.to.saturating_add(after),
        )
    }

    /// What `call`, a function of a range, answers at each of `steps`.
    pub(super) fn over(
        &mut self,
        call: &Call,
        expr: &Expr,
        steps: &[i64],
    ) -> Result<Vec<Line>, Fault> {
        // 1 where there is a sample, which is what an absence is told from.
        let by = match call.function.does {
            Does::Over(by) => by,
            _ => Over::Present,
        };
        let mut parameters = Vec::new();
        let mut range = None;
        for argument in &call.arguments {
            let argument = argument.bare();
            if argument.gives == Type::Matrix {
                range = Some(argument);
            } else {
                parameters = self.value(argument, steps)?.numbers();
            }
        }
        let range = range.ok_or((Kind::Type, expr.at))?;
        let ranged = self.ranged(range, steps)?;
        if !extends(by, ranged.extended) {
            return Err((Kind::Extended, range.at));
        }
        let mut lines = Vec::new();
        // The steps a quantile was asked at, each of which may warn.
        let mut asked = vec![false; steps.len()];
        for row in &ranged.rows {
            self.meter.samples(steps.len()).map_err(at(expr))?;
            let mut points = Vec::with_capacity(steps.len());
            for (place, step) in steps.iter().enumerate() {
                // One series may be asked for all the samples there are to
                // look at.
                self.meter.time().map_err(at(expr))?;
                let parameter = parameters.get(place).copied().unwrap_or_default();
                let window = ranged.window(*step, parameter);
                let samples = self.around(&row.samples, window);
                self.meter.reads(samples.len()).map_err(at(expr))?;
                points.push(over(by, samples, window));
                if let Some(asked) = asked.get_mut(place) {
                    *asked |= !samples.is_empty();
                }
            }
            let mut line = Line {
                labels: row.labels.clone(),
                unnamed: row.unnamed || !matches!(by, Over::First | Over::Last),
                points,
            };
            if !line.has_any() {
                continue;
            }
            if matches!(by, Over::Rate | Over::Increase) {
                self.notes.counter(line.labels.metric(), range.at);
            }
            if !self.delayed && line.unnamed {
                line.labels = line.labels.unnamed();
            }
            lines.push(line);
        }
        if by == Over::Quantile {
            let first = call
                .arguments
                .first()
                .map_or(expr.at, |first| first.bare().at);
            for (quantile, _) in parameters.iter().zip(asked).filter(|(_, asked)| *asked) {
                self.notes.quantile(*quantile, first);
            }
        }
        if matches!(call.function.does, Does::AbsentOverTime) {
            self.meter.samples(steps.len()).map_err(at(expr))?;
            return Ok(absent(range, &lines, steps.len()));
        }
        if self.delayed {
            return Ok(lines);
        }
        merged(lines).map_err(at(expr))
    }
}

/// Whether `by` can use the samples outside a range that is `extended`.
fn extends(by: Over, extended: Option<Extended>) -> bool {
    let grows = matches!(by, Over::Rate | Over::Increase | Over::Delta);
    match extended {
        None => true,
        Some(Extended::Smoothed) => grows,
        Some(Extended::Anchored) => grows || matches!(by, Over::Resets | Over::Changes),
    }
}

/// 1 at each of `steps` steps where none of `lines` has a value, with the
/// labels that `of` says are equal to a value. One it says so of twice is
/// left out, as Prometheus leaves it.
pub(super) fn absent(of: &Expr, lines: &[Line], steps: usize) -> Vec<Line> {
    let matchers = match &of.node {
        Node::Select(select) | Node::Range(select, _) => select.matchers.as_slice(),
        _ => &[],
    };
    let mut asked = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for matcher in matchers {
        // One that is not for a value takes away what was asked before it.
        if matcher.comparison() == Comparison::Equal && seen.insert(matcher.name()) {
            asked.insert(matcher.name(), matcher.value());
        } else {
            asked.remove(matcher.name());
        }
    }
    let labels = Labels::new(asked).unnamed();
    let points = (0..steps)
        .map(|step| {
            let none = lines.iter().all(|line| line.at(step).is_none());
            none.then_some(1.0)
        })
        .collect();
    alone(labels, points, true)
}

//! A query worked out from the samples its selectors were handed.
//!
//! Each expression is worked out for every step at once: a scalar is a
//! number for each, a vector a line of values for each series. That is the
//! same answer Prometheus works out step by step, with the labels handled
//! once for a series rather than once for each step.

mod aggregate;
mod binary;
mod call;
mod range;

use lunarlight_exposition::number::double;

use crate::ast::{Expr, Node, Select, Subquery};
use crate::error::Kind;
use crate::frame::Frame;
use crate::function::{Does, Over};
use crate::labels::Labels;
use crate::lex::Fault;
use crate::line::{Held, Line, merged};
use crate::meter::Meter;
use crate::notes::Notes;
use crate::samples::{Sample, Series, is_stale};
use crate::windows;

/// A query being worked out.
pub(crate) struct Evaluator<'q> {
    /// When it is asked.
    pub(crate) frame: Frame,
    /// Whether the labels that say what a metric is are kept until the
    /// query is answered.
    pub(crate) delayed: bool,
    /// The series of each selector, by its number, each in the order of its
    /// labels.
    pub(crate) fetched: &'q [Vec<Series>],
    /// What it may still cost.
    pub(crate) meter: Meter<'q>,
    /// What is said of the answer.
    pub(crate) notes: Notes,
}

/// A faulty `kind` at `expr`.
fn at(expr: &Expr) -> impl Fn(Kind) -> Fault {
    let at = expr.at;
    move |kind| (kind, at)
}

/// Whether `expr` answers the same at every step.
fn is_fixed(expr: &Expr) -> bool {
    match &expr.node {
        Node::Number(_) | Node::Text(_) => true,
        Node::Select(select) | Node::Range(select, _) => select.moment.pin.is_some(),
        Node::Subquery(subquery) => subquery.moment.pin.is_some(),
        Node::Paren(within) | Node::Signed(_, within) => is_fixed(within),
        Node::Binary(binary) => is_fixed(&binary.left) && is_fixed(&binary.right),
        Node::Aggregate(aggregate) => {
            is_fixed(&aggregate.of) && aggregate.parameter.as_ref().is_none_or(is_fixed)
        }
        Node::Call(call) => {
            let arguments = call.arguments.iter().all(is_fixed);
            match call.function.does {
                // Each reads the moment of the step itself.
                Does::Date(_) | Does::Time | Does::Over(Over::Predict) => false,
                Does::Timestamp => {
                    let first = call.arguments.first().map(Expr::bare);
                    arguments && first.is_some_and(|it| matches!(it.node, Node::Select(_)))
                }
                _ => arguments,
            }
        }
    }
}

impl<'q> Evaluator<'q> {
    /// What `expr` answers at each of `steps`.
    pub(crate) fn value(&mut self, expr: &Expr, steps: &[i64]) -> Result<Held, Fault> {
        self.meter.time().map_err(at(expr))?;
        let first = steps.get(..1).unwrap_or_default();
        if steps.len() <= 1 || !is_fixed(expr) {
            return self.fresh(expr, steps);
        }
        let mut once = self.fresh(expr, first)?;
        match &mut once {
            Held::Scalar(numbers) => {
                self.meter.samples(steps.len()).map_err(at(expr))?;
                let number = numbers.first().copied().unwrap_or(f64::NAN);
                numbers.resize(steps.len(), number);
            }
            Held::Vector(lines) => {
                let series = lines.len();
                self.meter.grid(series, steps.len()).map_err(at(expr))?;
                for line in lines {
                    let value = line.at(0);
                    line.points.resize(steps.len(), value);
                }
            }
        }
        Ok(once)
    }

    /// What `expr` answers at each of `steps`, each worked out.
    fn fresh(&mut self, expr: &Expr, steps: &[i64]) -> Result<Held, Fault> {
        match &expr.node {
            Node::Number(number) => {
                self.meter.samples(steps.len()).map_err(at(expr))?;
                Ok(Held::Scalar(vec![*number; steps.len()]))
            }
            Node::Paren(within) => self.value(within, steps),
            Node::Signed(negative, within) => {
                let held = self.value(within, steps)?;
                if !negative {
                    return Ok(held);
                }
                Ok(match held {
                    Held::Scalar(numbers) => {
                        Held::Scalar(numbers.into_iter().map(|number| -number).collect())
                    }
                    Held::Vector(lines) => {
                        Held::Vector(self.unnamed(each(lines, |_, value| Some(-value)), expr)?)
                    }
                })
            }
            Node::Select(select) => self.selected(select, expr, steps, false).map(Held::Vector),
            Node::Binary(binary) => self.binary(binary, expr, steps),
            Node::Aggregate(aggregate) => self.aggregate(aggregate, expr, steps).map(Held::Vector),
            Node::Call(call) => self.call(call, expr, steps),
            // The checks leave these two where a function takes them, which
            // reads them itself.
            Node::Text(_) | Node::Range(..) | Node::Subquery(_) => Err((Kind::Type, expr.at)),
        }
    }

    /// `lines` without the labels that say what the metric is, those of the
    /// same labels then made one; or marked for it, where they are kept
    /// until the end.
    fn unnamed(&self, mut lines: Vec<Line>, expr: &Expr) -> Result<Vec<Line>, Fault> {
        for line in &mut lines {
            line.unnamed = true;
            if !self.delayed {
                line.labels = line.labels.unnamed();
            }
        }
        if self.delayed {
            return Ok(lines);
        }
        merged(lines).map_err(at(expr))
    }

    /// The last sample of each series of `select` at each of `steps`: its
    /// value, or where it is `timed` its moment in seconds.
    fn selected(
        &mut self,
        select: &Select,
        expr: &Expr,
        steps: &[i64],
        timed: bool,
    ) -> Result<Vec<Line>, Fault> {
        let reference = self.frame.reference(&select.moment, expr.at)?;
        let fetched: &'q [Vec<Series>] = self.fetched;
        let mut lines = Vec::new();
        for series in fetched.get(select.id).into_iter().flatten() {
            self.meter.time().map_err(at(expr))?;
            self.meter.samples(steps.len()).map_err(at(expr))?;
            let points = steps
                .iter()
                .map(|step| {
                    let looked = reference.of(*step);
                    if select.extended.is_some() && !timed {
                        return self.smoothed(&series.samples, looked);
                    }
                    let sample = self.last(&series.samples, looked)?;
                    Some(if timed {
                        double(sample.at) / 1000.0
                    } else {
                        sample.value
                    })
                })
                .collect();
            let line = Line {
                labels: series.labels.clone(),
                unnamed: false,
                points,
            };
            if line.has_any() {
                lines.push(line);
            }
        }
        Ok(lines)
    }

    /// The last of `samples` up to the moment `looked`, where it is no older
    /// than is looked back and its series has not ended.
    fn last(&self, samples: &[Sample], looked: i64) -> Option<Sample> {
        let past = samples.partition_point(|sample| sample.at <= looked);
        let sample = samples.get(past.checked_sub(1)?)?;
        let oldest = looked.saturating_sub(self.frame.lookback);
        (sample.at > oldest && !is_stale(sample.value)).then_some(*sample)
    }

    /// The value drawn at the moment `looked` from those of `samples` that
    /// are no further from it than is looked back.
    fn smoothed(&self, samples: &[Sample], looked: i64) -> Option<f64> {
        let lookback = self.frame.lookback;
        let around = between(
            samples,
            looked.saturating_sub(lookback),
            looked.saturating_add(lookback),
        );
        windows::smoothed(around, looked)
    }

    /// The moments `subquery` asks its expression at for `steps`, and what
    /// it answers there.
    fn asked(
        &mut self,
        subquery: &Subquery,
        expr: &Expr,
        steps: &[i64],
    ) -> Result<(Vec<i64>, Vec<Line>), Fault> {
        let (Some(first), Some(last)) = (steps.first(), steps.last()) else {
            return Ok((Vec::new(), Vec::new()));
        };
        let (grid, _) = self.frame.grid(subquery, expr.at, *first, *last)?;
        self.meter.samples(grid.count()).map_err(at(expr))?;
        let moments = grid.moments();
        if moments.is_empty() {
            return Ok((moments, Vec::new()));
        }
        let lines = self.value(&subquery.of, &moments)?.lines();
        Ok((moments, lines))
    }

    /// What the query `root` answers as a vector over `steps`, its labels
    /// those it is answered with.
    pub(crate) fn answered(&mut self, root: &Expr, steps: &[i64]) -> Result<Held, Fault> {
        let mut lines = match self.value(root, steps)? {
            Held::Vector(lines) => lines,
            scalar @ Held::Scalar(_) => return Ok(scalar),
        };
        for line in &mut lines {
            if line.unnamed {
                line.labels = line.labels.unnamed();
            }
        }
        let mut lines = merged(lines).map_err(at(root))?;
        lines.retain(Line::has_any);
        Ok(Held::Vector(lines))
    }

    /// Every sample of the range `root` is, at the one moment `step`.
    pub(crate) fn matrix(&mut self, root: &Expr, step: i64) -> Result<Vec<Series>, Fault> {
        let ranged = self.ranged(root, &[step])?;
        let mut answered: Vec<Series> = Vec::new();
        for row in &ranged.rows {
            let window = ranged.window(step, 0.0);
            let around = self.around(&row.samples, window);
            self.meter
                .samples(around.len().saturating_add(2))
                .map_err(at(root))?;
            let samples = if window.extended.is_some() {
                windows::bounded(around, window)
            } else {
                around.to_vec()
            };
            if samples.is_empty() {
                continue;
            }
            let labels = if row.unnamed {
                row.labels.unnamed()
            } else {
                row.labels.clone()
            };
            answered.push(Series { labels, samples });
        }
        in_order(&mut answered);
        Ok(answered)
    }
}

/// Puts `series` in the order of their labels.
pub(crate) fn in_order(series: &mut [Series]) {
    series.sort_by(|one, other| one.labels.cmp(&other.labels));
}

/// Those of `samples` after the moment `from` and up to `to`.
fn between(samples: &[Sample], from: i64, to: i64) -> &[Sample] {
    let first = samples.partition_point(|sample| sample.at <= from);
    let past = samples.partition_point(|sample| sample.at <= to);
    samples.get(first..past).unwrap_or_default()
}

/// `lines` with each value what `made` makes of it at its step.
fn each(mut lines: Vec<Line>, made: impl Fn(usize, f64) -> Option<f64>) -> Vec<Line> {
    for line in &mut lines {
        for (step, point) in line.points.iter_mut().enumerate() {
            *point = point.and_then(|value| made(step, value));
        }
    }
    lines
}

/// The line of a value for each step that `made` has one at, with `labels`
/// alone; none where no step has.
fn alone(labels: Labels, points: Vec<Option<f64>>, unnamed: bool) -> Vec<Line> {
    let line = Line {
        labels,
        unnamed,
        points,
    };
    if line.has_any() {
        vec![line]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests;

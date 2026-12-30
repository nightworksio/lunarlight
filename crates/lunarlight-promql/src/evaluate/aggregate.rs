//! The series of a vector brought together.

use std::collections::BTreeMap;

use lunarlight_exposition::number;

use super::{Evaluator, at};
use crate::ast::{Aggregate, Aggregator, Expr, Node};
use crate::error::Kind;
use crate::labels::{Labels, OF_METRIC};
use crate::lex::Fault;
use crate::line::{Gathered, Line};
use crate::sums::{ranked, together};

/// The largest double that is a whole number below two to the sixty-third:
/// Prometheus keeps fewer series than this.
const MOST_KEPT: f64 = 9_223_372_036_854_774_784.0;

/// The smallest number it holds: it takes one above it, and keeps none.
const FEWEST_KEPT: f64 = -9_223_372_036_854_775_808.0;

impl Aggregate {
    /// The labels of the group a series with `labels` is in, `with` being
    /// one that a group by labels has besides.
    fn group(&self, labels: &Labels, with: Option<&str>) -> Labels {
        labels.that(|name| {
            let named = self.labels.iter().any(|label| label == name);
            if self.without {
                !named && !OF_METRIC.contains(&name)
            } else {
                named || with == Some(name)
            }
        })
    }
}

impl Evaluator<'_> {
    /// What `aggregate` answers at each of `steps`.
    pub(super) fn aggregate(
        &mut self,
        aggregate: &Aggregate,
        expr: &Expr,
        steps: &[i64],
    ) -> Result<Vec<Line>, Fault> {
        let parameter = aggregate.parameter.as_ref().map(Expr::bare);
        let place = parameter.map_or(expr.at, |parameter| parameter.at);
        if let Some(Node::Text(label)) = parameter.map(|parameter| &parameter.node) {
            let lines = self.value(&aggregate.of, steps)?.lines();
            return self.values_counted(aggregate, label, &lines, expr, steps.len());
        }
        let numbers = match parameter {
            Some(parameter) => self.value(parameter, steps)?.numbers(),
            None => Vec::new(),
        };
        let lines = self.value(&aggregate.of, steps)?.lines();
        let falling = match aggregate.by {
            Aggregator::Top => true,
            Aggregator::Bottom => false,
            by => {
                self.quantiles_noted(&numbers, place);
                return self.brought_together(aggregate, by, lines, &numbers, expr, steps.len());
            }
        };
        let Some(kept) = kept(&numbers).map_err(|kind| (kind, place))? else {
            return Ok(Vec::new());
        };
        let mut answered = Vec::new();
        for (_, mut group) in grouped(aggregate, lines) {
            self.meter.time().map_err(at(expr))?;
            let mut order = Vec::new();
            for (step, kept) in kept.iter().enumerate() {
                order = keep(&mut group, step, *kept, falling);
            }
            if steps.len() == 1 {
                // The answer about one moment is in the order of the values.
                let mut group: Vec<Option<Line>> = group.into_iter().map(Some).collect();
                let ordered = order
                    .into_iter()
                    .filter_map(|place| group.get_mut(place).and_then(Option::take));
                answered.extend(ordered);
            } else {
                answered.extend(group.into_iter().filter(Line::has_any));
            }
        }
        Ok(answered)
    }

    /// Warns of the quantiles in `numbers` that are none: of the largest and
    /// the smallest, or that one of them is no number.
    fn quantiles_noted(&mut self, numbers: &[f64], place: usize) {
        if numbers.iter().any(|number| number.is_nan()) {
            self.notes.quantile(f64::NAN, place);
            return;
        }
        for falling in [true, false] {
            let ends = crate::sums::extreme(numbers.iter().copied(), falling);
            if !ends.is_nan() {
                self.notes.quantile(ends, place);
            }
        }
    }

    /// One series for each group of `lines`, with what `by` makes of their
    /// values.
    fn brought_together(
        &mut self,
        aggregate: &Aggregate,
        by: Aggregator,
        lines: Vec<Line>,
        numbers: &[f64],
        expr: &Expr,
        steps: usize,
    ) -> Result<Vec<Line>, Fault> {
        let mut answered = Vec::new();
        for (labels, group) in grouped(aggregate, lines) {
            self.meter.time().map_err(at(expr))?;
            self.meter.samples(steps).map_err(at(expr))?;
            let mut values = Vec::with_capacity(group.len());
            let points = (0..steps)
                .map(|step| {
                    values.clear();
                    values.extend(group.iter().filter_map(|line| line.at(step)));
                    let parameter = numbers.get(step).copied().unwrap_or(f64::NAN);
                    (!values.is_empty()).then(|| together(by, &mut values, parameter))
                })
                .collect();
            let line = Line {
                labels,
                unnamed: group.iter().any(|line| line.unnamed),
                points,
            };
            if line.has_any() {
                answered.push(line);
            }
        }
        Ok(answered)
    }

    /// How many of `lines` have each value, the value being held in `label`.
    fn values_counted(
        &mut self,
        aggregate: &Aggregate,
        label: &str,
        lines: &[Line],
        expr: &Expr,
        steps: usize,
    ) -> Result<Vec<Line>, Fault> {
        let mut counted = Gathered::default();
        for line in lines {
            self.meter.time().map_err(at(expr))?;
            // Most series keep their value from one step to the next.
            let mut last: Option<(u64, usize)> = None;
            for step in 0..steps {
                let Some(value) = line.at(step) else {
                    continue;
                };
                let place = match last {
                    Some((bits, place)) if bits == value.to_bits() => place,
                    _ => {
                        let named = line.labels.with(label, &plain(value));
                        let labels = aggregate.group(&named, Some(label));
                        self.meter.text(labels.bytes()).map_err(at(expr))?;
                        counted.place(labels, false)
                    }
                };
                last = Some((value.to_bits(), place));
                counted
                    .count(place, (step, steps), &mut self.meter)
                    .map_err(at(expr))?;
            }
        }
        Ok(counted.lines())
    }
}

/// `value` as `count_values` writes it: never with an exponent.
fn plain(value: f64) -> String {
    if value.is_finite() {
        value.to_string()
    } else {
        number::general(value)
    }
}

/// `lines` in their groups, in the order the first of each comes in.
fn grouped(aggregate: &Aggregate, lines: Vec<Line>) -> Vec<(Labels, Vec<Line>)> {
    let mut places: BTreeMap<Labels, usize> = BTreeMap::new();
    let mut groups: Vec<(Labels, Vec<Line>)> = Vec::new();
    for line in lines {
        let labels = aggregate.group(&line.labels, None);
        let next = groups.len();
        let place = *places.entry(labels.clone()).or_insert(next);
        match groups.get_mut(place) {
            Some((_, group)) => group.push(line),
            None => groups.push((labels, vec![line])),
        }
    }
    groups
}

/// How many series each of `numbers` says to keep; none where not one of
/// them says to keep any.
fn kept(numbers: &[f64]) -> Result<Option<Vec<usize>>, Kind> {
    if numbers.iter().any(|number| number.is_nan()) {
        return Err(Kind::Parameter);
    }
    if numbers.iter().all(|number| *number < 1.0) {
        return Ok(None);
    }
    if !numbers
        .iter()
        .all(|number| *number > FEWEST_KEPT && *number < MOST_KEPT)
    {
        return Err(Kind::Parameter);
    }
    let whole = |number: &f64| {
        lunarlight_number::whole(*number)
            .and_then(|kept| usize::try_from(kept).ok())
            .unwrap_or_default()
    };
    Ok(Some(numbers.iter().map(whole).collect()))
}

/// Keeps the values of the first `kept` of `group` at the step `step`, the
/// largest first where it is `falling`, and answers which those are.
fn keep(group: &mut [Line], step: usize, kept: usize, falling: bool) -> Vec<usize> {
    let mut order: Vec<(usize, f64)> = group
        .iter()
        .enumerate()
        .filter_map(|(place, line)| Some((place, line.at(step)?)))
        .collect();
    order.sort_by(|one, other| ranked(one.1, other.1, falling));
    for (place, _) in order.iter().skip(kept) {
        let point = group
            .get_mut(*place)
            .and_then(|line| line.points.get_mut(step));
        if let Some(point) = point {
            *point = None;
        }
    }
    order.truncate(kept);
    order.into_iter().map(|(place, _)| place).collect()
}

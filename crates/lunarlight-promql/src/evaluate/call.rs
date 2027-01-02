//! The functions of a vector, and those of a number.

use std::collections::BTreeMap;

use lunarlight_exposition::number;
use lunarlight_number::{double, whole};

use super::range::absent;
use super::{Evaluator, alone, at, each};
use crate::ast::{Call, Expr, Node};
use crate::buckets::{Bucket, fraction, quantile};
use crate::dates::part;
use crate::error::Kind;
use crate::function::Does;
use crate::labels::Labels;
use crate::lex::Fault;
use crate::line::{Held, Line, merged};
use crate::sums::{larger, ranked, smaller};
use crate::template::Template;

/// The label that holds the bound of a bucket.
const BOUND: &str = "le";

/// One histogram: its labels but the bound's, and for each of its buckets
/// the bound and the counts.
type Histogram = (Labels, Vec<(f64, Vec<Option<f64>>)>);

/// The text `expr` is, which the checks of a query leave it to be.
pub(super) fn text(expr: Option<&Expr>) -> &str {
    match expr.map(|expr| &expr.bare().node) {
        Some(Node::Text(text)) => text,
        _ => "",
    }
}

/// The number `numbers` has for the step `step`.
fn number_at(numbers: Option<&Vec<f64>>, step: usize) -> f64 {
    numbers
        .and_then(|numbers| numbers.get(step))
        .copied()
        .unwrap_or(f64::NAN)
}

impl Evaluator<'_> {
    /// What `call` answers at each of `steps`.
    pub(super) fn call(&mut self, call: &Call, expr: &Expr, steps: &[i64]) -> Result<Held, Fault> {
        let does = call.function.does;
        let first = call.arguments.first().map(Expr::bare);
        if matches!(does, Does::Over(_) | Does::AbsentOverTime) {
            return self.over(call, expr, steps).map(Held::Vector);
        }
        if let (Does::Timestamp, Some(Node::Select(select))) = (does, first.map(|it| &it.node)) {
            let lines = self.selected(select, expr, steps, true)?;
            return self.unnamed(lines, expr).map(Held::Vector);
        }
        let mut lines = Vec::new();
        let mut numbers = Vec::new();
        for argument in &call.arguments {
            if matches!(argument.bare().node, Node::Text(_)) {
                continue;
            }
            match self.value(argument, steps)? {
                Held::Vector(vector) => lines = vector,
                Held::Scalar(scalar) => numbers.push(scalar),
            }
        }
        let count = steps.len();
        let one = |points: Vec<Option<f64>>| alone(Labels::default(), points, false);
        let lines = match does {
            Does::Time | Does::Pi => {
                self.meter.samples(count).map_err(at(expr))?;
                let made = |step: &i64| match does {
                    Does::Time => double(*step) / 1000.0,
                    _ => std::f64::consts::PI,
                };
                return Ok(Held::Scalar(steps.iter().map(made).collect()));
            }
            Does::Scalar => {
                self.meter.samples(count).map_err(at(expr))?;
                return Ok(Held::Scalar(
                    (0..count).map(|step| only(&lines, step)).collect(),
                ));
            }
            Does::Vector => one((0..count)
                .map(|step| Some(number_at(numbers.first(), step)))
                .collect()),
            Does::Date(of) if call.arguments.is_empty() => {
                self.meter.samples(count).map_err(at(expr))?;
                one(steps
                    .iter()
                    .map(|step| Some(part(of, step.div_euclid(1000))))
                    .collect())
            }
            Does::Absent => {
                self.meter.samples(count).map_err(at(expr))?;
                absent(first.unwrap_or(expr), &lines, count)
            }
            Does::Sort(falling) => self.sorted(lines, falling, expr, steps),
            Does::LabelReplace => self.replaced(lines, call, expr)?,
            Does::LabelJoin => self.joined(lines, call, expr)?,
            _ => {
                let lines = match does {
                    Does::HistogramQuantile | Does::HistogramFraction => {
                        self.histograms(lines, &numbers, call, expr, steps)?
                    }
                    _ => mapped(does, lines, &numbers, steps),
                };
                self.unnamed(lines, expr)?
            }
        };
        Ok(Held::Vector(lines))
    }

    /// `lines` in the order of their values, the largest first where it is
    /// `falling`. Over several steps they have no one order.
    fn sorted(
        &mut self,
        mut lines: Vec<Line>,
        falling: bool,
        expr: &Expr,
        steps: &[i64],
    ) -> Vec<Line> {
        if self.frame.start != self.frame.end {
            self.notes.sorted(expr.at);
        }
        if steps.len() == 1 {
            let value = |line: &Line| line.at(0).unwrap_or(f64::NAN);
            lines.sort_by(|one, other| ranked(value(one), value(other), falling));
        }
        lines
    }

    /// `lines` with a label set to what its replacement makes of another,
    /// where that one matches.
    fn replaced(
        &mut self,
        mut lines: Vec<Line>,
        call: &Call,
        expr: &Expr,
    ) -> Result<Vec<Line>, Fault> {
        let argument = |place: usize| text(call.arguments.get(place));
        let (label, from) = (argument(1), argument(3));
        let template = Template::new(argument(2));
        // Every call of it was read with one.
        let expression = call.expression.as_ref().ok_or((Kind::Regex, expr.at))?;
        for line in &mut lines {
            self.meter.time().map_err(at(expr))?;
            let source = line.labels.clone();
            let text = source.get(from);
            self.meter.work(expression.work(text)).map_err(at(expr))?;
            let Some(matched) = expression.captures(text) else {
                continue;
            };
            self.meter
                .text(template.length(&matched))
                .map_err(at(expr))?;
            set(line, label, &template.filled(&matched));
        }
        merged(lines).map_err(at(expr))
    }

    /// `lines` with a label set to several others with a text between them.
    fn joined(
        &mut self,
        mut lines: Vec<Line>,
        call: &Call,
        expr: &Expr,
    ) -> Result<Vec<Line>, Fault> {
        let mut texts = call.arguments.iter().skip(1).map(|it| text(Some(it)));
        let label = texts.next().unwrap_or_default();
        let between = texts.next().unwrap_or_default();
        let from: Vec<&str> = texts.collect();
        for line in &mut lines {
            self.meter.time().map_err(at(expr))?;
            let source = line.labels.clone();
            let parts: Vec<&str> = from.iter().map(|name| source.get(name)).collect();
            let length = parts.iter().fold(0_usize, |sum, part| {
                sum.saturating_add(part.len()).saturating_add(between.len())
            });
            self.meter.text(length).map_err(at(expr))?;
            set(line, label, &parts.join(between));
        }
        merged(lines).map_err(at(expr))
    }

    /// The quantile or the fraction of each histogram whose buckets `lines`
    /// are.
    fn histograms(
        &mut self,
        lines: Vec<Line>,
        numbers: &[Vec<f64>],
        call: &Call,
        expr: &Expr,
        steps: &[i64],
    ) -> Result<Vec<Line>, Fault> {
        let place = |argument: Option<&Expr>| argument.map_or(expr.at, |it| it.bare().at);
        let of = place(call.arguments.last());
        let is_quantile = matches!(call.function.does, Does::HistogramQuantile);
        if is_quantile {
            let asked = place(call.arguments.first());
            for quantile in numbers.first().into_iter().flatten() {
                self.notes.quantile(*quantile, asked);
            }
        }
        let histograms = self.histograms_of(lines, of);
        let mut answered = Vec::with_capacity(histograms.len());
        for (labels, buckets) in histograms {
            self.meter.time().map_err(at(expr))?;
            self.meter.samples(steps.len()).map_err(at(expr))?;
            // The name is told only where it is still known in the end.
            let name = if self.delayed { labels.metric() } else { "" };
            let mut points = Vec::with_capacity(steps.len());
            for (step, moment) in steps.iter().enumerate() {
                self.meter.reads(buckets.len()).map_err(at(expr))?;
                let counted: Vec<Bucket> = buckets
                    .iter()
                    .filter_map(|(bound, counts)| {
                        Some(Bucket {
                            bound: *bound,
                            count: counts.get(step).copied().flatten()?,
                        })
                    })
                    .collect();
                if counted.is_empty() {
                    points.push(None);
                    continue;
                }
                let first = number_at(numbers.first(), step);
                points.push(Some(if is_quantile {
                    let (value, fixed) = quantile(first, counted);
                    if let Some(fixed) = fixed {
                        self.notes.fixed(fixed, name, *moment, of);
                    }
                    value
                } else {
                    fraction(first, number_at(numbers.get(1), step), counted)
                }));
            }
            answered.push(Line {
                labels,
                unnamed: false,
                points,
            });
        }
        Ok(answered)
    }

    /// The histograms whose buckets `lines` are, in the order their first
    /// buckets come in. One whose bound is no number is left out, and noted
    /// at byte `of`.
    fn histograms_of(&mut self, lines: Vec<Line>, of: usize) -> Vec<Histogram> {
        let mut places: BTreeMap<Labels, usize> = BTreeMap::new();
        let mut histograms: Vec<Histogram> = Vec::new();
        for line in lines {
            let written = line.labels.get(BOUND);
            let Some(bound) = number::read(written).filter(|bound| !bound.is_nan()) else {
                let name = if self.delayed {
                    line.labels.metric()
                } else {
                    ""
                };
                self.notes.bucket(written, name, of);
                continue;
            };
            let labels = line.labels.that(|name| name != BOUND);
            let next = histograms.len();
            let place = *places.entry(labels.clone()).or_insert(next);
            match histograms.get_mut(place) {
                Some((_, buckets)) => buckets.push((bound, line.points)),
                None => histograms.push((labels, vec![(bound, line.points)])),
            }
        }
        histograms
    }
}

/// The value of the one of `lines` that has one at the step `step`; no
/// number where there is none, or are several.
fn only(lines: &[Line], step: usize) -> f64 {
    let mut found = lines.iter().filter_map(|line| line.at(step));
    match (found.next(), found.next()) {
        (Some(only), None) => only,
        _ => f64::NAN,
    }
}

/// `lines` with each value what the function `does` makes of it, `numbers`
/// being what else it was given.
fn mapped(does: Does, lines: Vec<Line>, numbers: &[Vec<f64>], steps: &[i64]) -> Vec<Line> {
    let given = |place: usize, step: usize| number_at(numbers.get(place), step);
    match does {
        Does::Math(made) => each(lines, |_, value| Some(made(value))),
        Does::Date(of) => each(lines, |_, value| {
            Some(whole(value.floor()).map_or(f64::NAN, |seconds| part(of, seconds)))
        }),
        Does::Timestamp => each(lines, |step, _| {
            steps.get(step).map(|step| double(*step) / 1000.0)
        }),
        Does::Clamp => each(lines, |step, value| {
            let (least, most) = (given(0, step), given(1, step));
            if most < least {
                // Between bounds the wrong way round there is nothing.
                None
            } else {
                Some(larger(least, smaller(most, value)))
            }
        }),
        Does::ClampMin => each(lines, |step, value| Some(larger(given(0, step), value))),
        Does::ClampMax => each(lines, |step, value| Some(smaller(given(0, step), value))),
        Does::Round => each(lines, |step, value| {
            let to = if numbers.is_empty() {
                1.0
            } else {
                given(0, step)
            };
            let inverse = 1.0 / to;
            Some((value * inverse + 0.5).floor() / inverse)
        }),
        // What only a native histogram has, no number has.
        _ => Vec::new(),
    }
}

/// Sets the label `name` of `line`. A metric that is given a name keeps it.
fn set(line: &mut Line, name: &str, value: &str) {
    line.labels = line.labels.with(name, value);
    if name == crate::labels::NAME {
        line.unnamed = false;
    }
}

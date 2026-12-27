//! What an expression answers over the steps of a query.

use std::collections::BTreeMap;

use crate::error::Kind;
use crate::labels::Labels;
use crate::meter::Meter;

/// A series that was worked out: a value, or none, for each step.
#[derive(Debug, Clone)]
pub(crate) struct Line {
    /// Its labels.
    pub(crate) labels: Labels,
    /// Whether the labels that say what the metric is go once the query is
    /// answered, where the engine keeps them until then.
    pub(crate) unnamed: bool,
    /// Its values.
    pub(crate) points: Vec<Option<f64>>,
}

impl Line {
    /// Whether it has a value at any step.
    pub(crate) fn has_any(&self) -> bool {
        self.points.iter().any(Option::is_some)
    }

    /// Its value at the step `step`.
    pub(crate) fn at(&self, step: usize) -> Option<f64> {
        self.points.get(step).copied().flatten()
    }
}

/// What an expression answers.
#[derive(Debug, Clone)]
pub(crate) enum Held {
    /// A number for each step.
    Scalar(Vec<f64>),
    /// Series.
    Vector(Vec<Line>),
}

impl Held {
    /// The series, of which a scalar has none.
    pub(crate) fn lines(self) -> Vec<Line> {
        match self {
            Self::Vector(lines) => lines,
            Self::Scalar(_) => Vec::new(),
        }
    }

    /// The numbers, of which a vector has none.
    pub(crate) fn numbers(self) -> Vec<f64> {
        match self {
            Self::Scalar(numbers) => numbers,
            Self::Vector(_) => Vec::new(),
        }
    }
}

/// Series put together value by value, those with the same labels being one.
#[derive(Debug, Default)]
pub(crate) struct Gathered {
    places: BTreeMap<Labels, usize>,
    lines: Vec<Line>,
}

impl Gathered {
    /// The place of the series with `labels`, which has none yet of its
    /// values.
    pub(crate) fn place(&mut self, labels: Labels, unnamed: bool) -> usize {
        let next = self.lines.len();
        let place = *self.places.entry(labels.clone()).or_insert(next);
        if place == next {
            self.lines.push(Line {
                labels,
                unnamed,
                points: Vec::new(),
            });
        }
        place
    }

    /// Room for the values of the series at `place` at `steps` steps, taken
    /// from `meter` the first time.
    fn room(
        &mut self,
        place: usize,
        steps: usize,
        meter: &mut Meter<'_>,
    ) -> Result<&mut [Option<f64>], Kind> {
        let Some(line) = self.lines.get_mut(place) else {
            return Ok(&mut []);
        };
        if line.points.is_empty() {
            meter.samples(steps)?;
            line.points = vec![None; steps];
        }
        Ok(&mut line.points)
    }

    /// Gives the series at `place` the value `value` at the step `step` of
    /// `steps`, where it has none.
    pub(crate) fn put(
        &mut self,
        place: usize,
        (step, steps): (usize, usize),
        value: f64,
        meter: &mut Meter<'_>,
    ) -> Result<(), Kind> {
        if let Some(point) = self.room(place, steps, meter)?.get_mut(step)
            && point.replace(value).is_some()
        {
            return Err(Kind::SameLabels);
        }
        Ok(())
    }

    /// Adds one to the value of the series at `place` at the step `step`.
    pub(crate) fn count(
        &mut self,
        place: usize,
        (step, steps): (usize, usize),
        meter: &mut Meter<'_>,
    ) -> Result<(), Kind> {
        if let Some(point) = self.room(place, steps, meter)?.get_mut(step) {
            *point = Some(point.unwrap_or(0.0) + 1.0);
        }
        Ok(())
    }

    /// The series that have a value, in the order they were first put in.
    pub(crate) fn lines(self) -> Vec<Line> {
        let mut lines = self.lines;
        lines.retain(|line| !line.points.is_empty());
        lines
    }
}

/// `lines` with those of the same labels made one, where no step has a value
/// of two of them.
pub(crate) fn merged(lines: Vec<Line>) -> Result<Vec<Line>, Kind> {
    let mut places: BTreeMap<Labels, usize> = BTreeMap::new();
    let mut kept: Vec<Line> = Vec::with_capacity(lines.len());
    for line in lines {
        let next = kept.len();
        let place = *places.entry(line.labels.clone()).or_insert(next);
        let Some(held) = kept.get_mut(place) else {
            kept.push(line);
            continue;
        };
        for (point, value) in held.points.iter_mut().zip(line.points) {
            if let Some(value) = value
                && point.replace(value).is_some()
            {
                return Err(Kind::SameLabels);
            }
        }
    }
    Ok(kept)
}

#[cfg(test)]
mod tests;

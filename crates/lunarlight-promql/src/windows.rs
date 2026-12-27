//! What a function works out from the samples of a range.

use lunarlight_exposition::number::double;

use crate::ast::Extended;
use crate::function::Over;
use crate::samples::Sample;
use crate::sums::{Sum, counted, extreme, mean, quantile, same};

/// The range a function looks at, and what else it is told.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Window {
    /// The moment before the range: a sample at it is not in it.
    pub(crate) from: i64,
    /// The last moment of the range.
    pub(crate) to: i64,
    /// The moment the function is asked for.
    pub(crate) step: i64,
    /// How the samples outside the range are read.
    pub(crate) extended: Option<Extended>,
    /// Which quantile, or how far ahead.
    pub(crate) parameter: f64,
}

/// The seconds from `from` to `to`.
fn seconds(from: i64, to: i64) -> f64 {
    double(to.saturating_sub(from)) / 1000.0
}

/// What `by` answers for `samples`, those in `window` and, where it is
/// extended, those around it; none where they are too few.
pub(crate) fn over(by: Over, samples: &[Sample], window: Window) -> Option<f64> {
    let first = samples.first()?;
    let last = samples.last()?;
    let values = samples.iter().map(|sample| sample.value);
    Some(match by {
        Over::Rate | Over::Increase | Over::Delta if window.extended.is_some() => {
            drawn(by, samples, window)?
        }
        Over::Rate | Over::Increase | Over::Delta => extrapolated(by, samples, window)?,
        Over::InstantRate | Over::InstantDelta => between_last(by, samples)?,
        Over::Resets | Over::Changes => turns(by, samples, window)?,
        Over::Slope => line(samples, first.at)?.0,
        Over::Predict => {
            let (slope, now) = line(samples, window.step)?;
            slope * window.parameter + now
        }
        Over::Average => mean(values),
        Over::Sum => values.fold(Sum::default(), Sum::plus).bounded(),
        Over::Count => counted(samples.len()),
        Over::Least => extreme(values, false),
        Over::Most => extreme(values, true),
        Over::First => first.value,
        Over::Last => last.value,
        Over::Present => 1.0,
        Over::Deviation => variance(values).sqrt(),
        Over::Variance => variance(values),
        Over::Quantile => quantile(window.parameter, &mut values.collect::<Vec<f64>>()),
    })
}

/// How much a counter that went through `values` grew, one that fell having
/// started again from none, beyond what lies between its ends.
fn restarted(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut grown = 0.0;
    let mut before = None;
    for value in values {
        if let Some(before) = before.filter(|before| value < *before) {
            grown += before;
        }
        before = Some(value);
    }
    grown
}

/// How much a series grew over the range, or in a second of it, drawn on to
/// the ends of the range as Prometheus does.
///
/// The samples seldom lie at the ends. Where the first lies about as far
/// from its end as samples do from each other, the growth is taken to have
/// started there; where it lies further, only half of such a distance
/// before the sample. The last goes the same way. A counter is never drawn
/// back past the moment it would have been none.
fn extrapolated(by: Over, samples: &[Sample], window: Window) -> Option<f64> {
    let (first, last) = (samples.first()?, samples.last()?);
    let steps = samples.len().checked_sub(1).filter(|steps| *steps > 0)?;
    let counts = by != Over::Delta;
    let mut grown = last.value - first.value;
    if counts {
        // Each fall is added on its own, in the order they came.
        let mut before = first.value;
        for sample in samples {
            if sample.value < before {
                grown += before;
            }
            before = sample.value;
        }
    }
    let covered = seconds(first.at, last.at);
    let apart = covered / counted(steps);
    let far = apart * 1.1;
    let mut start = seconds(window.from, first.at);
    let mut end = seconds(last.at, window.to);
    if start >= far {
        start = apart / 2.0;
    }
    if counts && grown.is_sign_positive() && first.value >= 0.0 {
        // Where it grew by nothing this is endless or no number, and the
        // smaller of the two is the start.
        start = start.min(covered * (first.value / grown));
    }
    if end >= far {
        end = apart / 2.0;
    }
    let mut factor = if covered > 0.0 {
        (covered + start + end) / covered
    } else {
        1.0
    };
    if by == Over::Rate {
        factor /= seconds(window.from, window.to);
    }
    Some(grown * factor)
}

/// The value of a series at each end of a range, and the samples strictly
/// between them.
struct Ends<'s> {
    left: f64,
    right: f64,
    within: &'s [Sample],
}

/// The ends of `window` read from `samples`, which go on around it. A value
/// drawn between two of them starts from none where a series that `counts`
/// fell. None where the samples say nothing about the range.
fn ends(samples: &[Sample], window: Window, counts: bool) -> Option<Ends<'_>> {
    let (from, to) = (window.from, window.to);
    let smoothed = window.extended == Some(Extended::Smoothed);
    let mut last = samples.len().checked_sub(1)?;
    let first = samples
        .get(..last)?
        .partition_point(|sample| sample.at <= from)
        .saturating_sub(1);
    if smoothed {
        last = samples
            .get(..last)?
            .partition_point(|sample| sample.at < to);
    }
    let (one, other) = (samples.get(first)?, samples.get(last)?);
    if other.at <= from || (smoothed && one.at > to) {
        return None;
    }
    let left = if one.at < from && smoothed {
        drawn_at(*one, *samples.get(first.saturating_add(1))?, from, counts)
    } else {
        one.value
    };
    let right = match last.checked_sub(1).and_then(|before| samples.get(before)) {
        // An anchored range is handed no sample after it.
        Some(before) if other.at > to => drawn_at(*before, *other, to, counts),
        _ => other.value,
    };
    let inner = if one.at <= from {
        first.saturating_add(1)
    } else {
        first
    };
    let outer = if other.at >= to {
        last
    } else {
        last.saturating_add(1)
    };
    Some(Ends {
        left,
        right,
        within: samples.get(inner..outer).unwrap_or_default(),
    })
}

/// The value at `at` on the line from `one` to `other`, which starts from
/// none where a series that `counts` fell between them.
fn drawn_at(one: Sample, other: Sample, at: i64, counts: bool) -> f64 {
    let from = if counts && other.value < one.value {
        0.0
    } else {
        one.value
    };
    let passed = double(at.saturating_sub(one.at));
    from + (other.value - from) * passed / double(other.at.saturating_sub(one.at))
}

/// How much a series grew over an extended range, or in a second of it.
fn drawn(by: Over, samples: &[Sample], window: Window) -> Option<f64> {
    let counts = by != Over::Delta;
    let ends = ends(samples, window, counts)?;
    let mut grown = ends.right - ends.left;
    if counts {
        let between = ends.within.iter().map(|sample| sample.value);
        grown += restarted(
            std::iter::once(ends.left)
                .chain(between)
                .chain(std::iter::once(ends.right)),
        );
    }
    Some(if by == Over::Rate {
        grown / seconds(window.from, window.to)
    } else {
        grown
    })
}

/// The samples of an extended range on its own: one at each of its ends,
/// and those between them.
pub(crate) fn bounded(samples: &[Sample], window: Window) -> Vec<Sample> {
    let Some(ends) = ends(samples, window, false) else {
        return Vec::new();
    };
    let at = |at, value| std::iter::once(Sample { at, value });
    at(window.from, ends.left)
        .chain(ends.within.iter().copied())
        .chain(at(window.to, ends.right))
        .collect()
}

/// The value at the moment `at` of a smoothed selector: that of a sample
/// there, one drawn between the two around it, or that of the last before.
pub(crate) fn smoothed(samples: &[Sample], at: i64) -> Option<f64> {
    let next = samples.partition_point(|sample| sample.at < at);
    let after = samples.get(next);
    if let Some(sample) = after.filter(|sample| sample.at == at) {
        return Some(sample.value);
    }
    let before = samples.get(next.checked_sub(1)?)?;
    Some(after.map_or(before.value, |after| drawn_at(*before, *after, at, false)))
}

/// How much a series changed between its last two samples, or in a second
/// between them.
fn between_last(by: Over, samples: &[Sample]) -> Option<f64> {
    let last = samples.last()?;
    let before = samples.get(samples.len().checked_sub(2)?)?;
    let apart = seconds(before.at, last.at);
    if apart <= 0.0 {
        return None;
    }
    let change = last.value - before.value;
    if by == Over::InstantDelta {
        return Some(change);
    }
    // A counter that fell started again from none.
    let grown = if last.value < before.value {
        last.value
    } else {
        change
    };
    Some(grown / apart)
}

/// How often a series fell, or changed. An anchored range takes the last
/// sample before it along.
fn turns(by: Over, samples: &[Sample], window: Window) -> Option<f64> {
    let mut from = 0;
    if window.extended.is_some() {
        let within = samples.partition_point(|sample| sample.at <= window.from);
        samples.get(within)?;
        from = within.saturating_sub(1);
    }
    let pairs = samples
        .iter()
        .skip(from)
        .zip(samples.iter().skip(from.saturating_add(1)));
    let turned = pairs.filter(|(one, other)| {
        if by == Over::Resets {
            other.value < one.value
        } else {
            !same(one.value, other.value)
        }
    });
    Some(counted(turned.count()))
}

/// The slope, in a second, of the line nearest to `samples`, and where the
/// line is at the moment `at`; none where one sample is all there is.
fn line(samples: &[Sample], at: i64) -> Option<(f64, f64)> {
    let first = samples.first()?.value;
    samples.get(1)?;
    if samples
        .iter()
        .all(|sample| same_number(sample.value, first))
    {
        // A line through equal values is flat, whatever is rounded off.
        return Some(if first.is_infinite() {
            (f64::NAN, f64::NAN)
        } else {
            (0.0, first)
        });
    }
    let mut times = Sum::default();
    let mut values = Sum::default();
    let mut products = Sum::default();
    let mut squares = Sum::default();
    for sample in samples {
        let time = seconds(at, sample.at);
        times = times.plus(time);
        values = values.plus(sample.value);
        products = products.plus(time * sample.value);
        squares = squares.plus(time * time);
    }
    let count = counted(samples.len());
    let (times, values) = (times.value(), values.value());
    let together = products.value() - times * values / count;
    let spread = squares.value() - times * times / count;
    let slope = together / spread;
    Some((slope, values / count - slope * times / count))
}

/// Whether two values are the same number: what is none is not.
fn same_number(one: f64, other: f64) -> bool {
    same(one, other) && !one.is_nan()
}

/// The variance of `values`, what each step rounds off kept.
fn variance(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut count = 0.0;
    let mut mean = Sum::default();
    let mut squares = Sum::default();
    for value in values {
        count += 1.0;
        let away = value - mean.value();
        mean = mean.plus(away / count);
        squares = squares.plus(away * (value - mean.value()));
    }
    squares.value() / count
}

#[cfg(test)]
mod tests;

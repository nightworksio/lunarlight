//! The quantile and the fraction of a histogram that is counted in buckets,
//! each a series of its own.

use std::cmp::Ordering;

use crate::notes::Fixed;
use crate::sums::{larger, ranked, same, smaller};

/// How far two counts may be apart, for their size, and still be one that
/// was rounded twice.
const ROUNDED: f64 = 1e-12;

/// A bucket: how many values were at most its bound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bucket {
    /// The bound.
    pub(crate) bound: f64,
    /// How many values.
    pub(crate) count: f64,
}

/// `buckets` in the order of their bounds, those of one bound added up; none
/// where the last is not without a bound, as it has to be to say how many
/// values there are in all.
fn ordered(mut buckets: Vec<Bucket>) -> Option<Vec<Bucket>> {
    buckets.sort_by(|one, other| ranked(one.bound, other.bound, false));
    if buckets.last()?.bound < f64::INFINITY {
        return None;
    }
    let mut kept: Vec<Bucket> = Vec::with_capacity(buckets.len());
    for bucket in buckets {
        match kept.last_mut() {
            Some(last) if same(last.bound, bucket.bound) => last.count += bucket.count,
            _ => kept.push(bucket),
        }
    }
    Some(kept)
}

/// Whether two counts are the same but for what was rounded off.
fn alike(one: f64, other: f64) -> bool {
    if same(one, other) {
        return true;
    }
    let sum = one.abs() + other.abs();
    let apart = (one - other).abs();
    apart / sum.clamp(f64::MIN_POSITIVE, f64::MAX) < ROUNDED
}

/// Raises each count of `buckets` that is less than the one before it, and
/// what was raised, where it was by more than rounding.
fn raised(buckets: &mut [Bucket]) -> Option<Fixed> {
    let (first, others) = buckets.split_first_mut()?;
    let mut before = first.count;
    let mut fixed: Option<Fixed> = None;
    for bucket in others {
        let count = bucket.count;
        if alike(before, count) {
            bucket.count = before;
        } else if count.partial_cmp(&before) == Some(Ordering::Less) {
            bucket.count = before;
            let by = before - count;
            fixed = Some(fixed.map_or(
                Fixed {
                    lowest: bucket.bound,
                    highest: bucket.bound,
                    by,
                },
                |held| Fixed {
                    // The bounds come in order.
                    highest: bucket.bound,
                    by: larger(held.by, by),
                    ..held
                },
            ));
        } else {
            before = count;
        }
    }
    fixed
}

/// The value below which the part `quantile` of a histogram's values are,
/// taken to be spread evenly in each bucket, and what had to be changed for
/// its counts to go up.
pub(crate) fn quantile(quantile: f64, buckets: Vec<Bucket>) -> (f64, Option<Fixed>) {
    if quantile.is_nan() {
        return (f64::NAN, None);
    }
    if quantile < 0.0 {
        return (f64::NEG_INFINITY, None);
    }
    if quantile > 1.0 {
        return (f64::INFINITY, None);
    }
    let Some(mut buckets) = ordered(buckets) else {
        return (f64::NAN, None);
    };
    let fixed = raised(&mut buckets);
    (within(quantile, &buckets).unwrap_or(f64::NAN), fixed)
}

/// Where the part `quantile` of the values of `buckets`, two at least, ends.
fn within(quantile: f64, buckets: &[Bucket]) -> Option<f64> {
    let (all, bounded) = buckets.split_last()?;
    let highest = bounded.last()?;
    if all.count == 0.0 {
        return None;
    }
    let rank = quantile * all.count;
    let Some(place) = bounded.iter().position(|bucket| bucket.count >= rank) else {
        // Nothing says how far past the highest bound a value is.
        return Some(highest.bound);
    };
    let bucket = bounded.get(place)?;
    let before = place.checked_sub(1).and_then(|before| bounded.get(before));
    let (from, below) = match before {
        Some(before) => (before.bound, before.count),
        // Nothing says how far below a bound of none a value is either.
        None if bucket.bound <= 0.0 => return Some(bucket.bound),
        None => (0.0, 0.0),
    };
    Some(from + (bucket.bound - from) * ((rank - below) / (bucket.count - below)))
}

/// The part of a histogram's values that are above `lower` and at most
/// `upper`, spread as [`quantile`] takes them to be.
pub(crate) fn fraction(lower: f64, upper: f64, buckets: Vec<Bucket>) -> f64 {
    let Some(buckets) = ordered(buckets) else {
        return f64::NAN;
    };
    let all = buckets.last().map_or(0.0, |bucket| bucket.count);
    if all == 0.0 || lower.is_nan() || upper.is_nan() {
        return f64::NAN;
    }
    if lower >= upper {
        return 0.0;
    }
    (below(upper, &buckets, all) - below(lower, &buckets, all)) / all
}

/// How many of the `all` values of `buckets` are below `value`.
fn below(value: f64, buckets: &[Bucket], all: f64) -> f64 {
    let mut counted = 0.0;
    let mut from = match buckets.first() {
        Some(first) if first.bound > 0.0 => 0.0,
        _ => f64::NEG_INFINITY,
    };
    for bucket in buckets {
        if from >= value {
            return smaller(counted, all);
        }
        if value < bucket.bound {
            // A bucket without a lower bound has every value at its upper.
            let reached = if from.is_infinite() {
                bucket.count
            } else {
                counted + (bucket.count - counted) * (value - from) / (bucket.bound - from)
            };
            return smaller(reached, all);
        }
        counted = bucket.count;
        from = bucket.bound;
    }
    all
}

#[cfg(test)]
mod tests;

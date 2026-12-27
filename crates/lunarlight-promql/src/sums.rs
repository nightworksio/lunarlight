//! What is worked out from numbers, in the order of operations Prometheus
//! has: a sum in another order is another double.

use std::cmp::Ordering;

use lunarlight_exposition::number::{double, whole};

use crate::ast::{Aggregator, Arithmetic, Compare};

/// The largest whole number each one below which is a double, and the most
/// the operators on bits take.
const MOST_BITS: i64 = 0x001f_ffff_ffff_ffff;

/// `count` as a double.
pub(crate) fn counted(count: usize) -> f64 {
    double(i64::try_from(count).unwrap_or(i64::MAX))
}

/// Whether two values are the same number, or neither is one.
pub(crate) fn same(one: f64, other: f64) -> bool {
    one.partial_cmp(&other) == Some(Ordering::Equal) || (one.is_nan() && other.is_nan())
}

/// What `by` answers for `one` and `other`.
pub(crate) fn arithmetic(by: Arithmetic, one: f64, other: f64) -> f64 {
    let bits = |made: fn(i64, i64) -> i64| match (bits(one), bits(other)) {
        (Some(one), Some(other)) => double(made(one, other)),
        _ => f64::NAN,
    };
    match by {
        Arithmetic::Add => one + other,
        Arithmetic::Subtract => one - other,
        Arithmetic::Multiply => one * other,
        Arithmetic::Divide => one / other,
        Arithmetic::Remainder => one % other,
        Arithmetic::Power => one.powf(other),
        Arithmetic::Atan2 => one.atan2(other),
        Arithmetic::And => bits(|one, other| one & other),
        Arithmetic::Or => bits(|one, other| one | other),
        Arithmetic::Xor => bits(|one, other| one ^ other),
    }
}

/// `value` as the whole number whose bits an operator takes.
fn bits(value: f64) -> Option<i64> {
    whole(value).filter(|bits| (0..=MOST_BITS).contains(bits) && same(double(*bits), value))
}

/// Whether `one` compares with `other` as `by` says.
pub(crate) fn compares(by: Compare, one: f64, other: f64) -> bool {
    let equal = one.partial_cmp(&other) == Some(Ordering::Equal);
    match by {
        Compare::Equal => equal,
        Compare::NotEqual => !equal,
        Compare::Less => one < other,
        Compare::AtMost => one <= other,
        Compare::More => one > other,
        Compare::AtLeast => one >= other,
    }
}

/// How `one` is ordered to `other`, the smallest first or the largest where
/// it is `falling`, and what is no number after every one that is.
pub(crate) fn ranked(one: f64, other: f64, falling: bool) -> Ordering {
    let order = one.partial_cmp(&other).unwrap_or(Ordering::Equal);
    one.is_nan()
        .cmp(&other.is_nan())
        .then(if falling { order.reverse() } else { order })
}

/// The larger of the two, as Go has it: no number where either is none,
/// unless one of them is larger than every number.
pub(crate) fn larger(one: f64, other: f64) -> f64 {
    if one == f64::INFINITY || other == f64::INFINITY {
        f64::INFINITY
    } else if one.is_nan() || other.is_nan() {
        f64::NAN
    } else {
        one.max(other)
    }
}

/// The smaller of the two, as Go has it.
pub(crate) fn smaller(one: f64, other: f64) -> f64 {
    -larger(-one, -other)
}

/// A sum that keeps what each addition rounds off, by Neumaier's method.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Sum {
    total: f64,
    /// What was rounded off.
    rest: f64,
}

impl Sum {
    /// The sum of `first` alone.
    pub(crate) const fn of(first: f64) -> Self {
        Self {
            total: first,
            rest: 0.0,
        }
    }

    /// The sum with `value` added.
    pub(crate) fn plus(self, value: f64) -> Self {
        let total = self.total + value;
        let rest = if total.is_infinite() {
            0.0
        } else if self.total.abs() >= value.abs() {
            self.rest + ((self.total - total) + value)
        } else {
            self.rest + ((value - total) + self.total)
        };
        Self { total, rest }
    }

    /// Both parts times `by`.
    fn times(self, by: f64) -> Self {
        Self {
            total: by * self.total,
            rest: by * self.rest,
        }
    }

    /// The sum, what was rounded off put back.
    pub(crate) fn value(self) -> f64 {
        self.total + self.rest
    }

    /// The sum, which is infinite where its total is.
    pub(crate) fn bounded(self) -> f64 {
        if self.total.is_infinite() {
            self.total
        } else {
            self.value()
        }
    }
}

/// The sum of `values`, which is that of the first where there is one.
///
/// It starts from the first and not from none, as a sum of two infinities
/// or of negative zeroes shows.
pub(crate) fn added(values: impl IntoIterator<Item = f64>) -> Sum {
    let mut values = values.into_iter();
    let first = Sum::of(values.next().unwrap_or_default());
    values.fold(first, Sum::plus)
}

/// The mean of `values`; no number where there are none.
///
/// They are added up and divided once, which rounds least, until the sum
/// would pass the largest double. From there on the mean itself is moved by
/// each value.
pub(crate) fn mean(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut values = values.into_iter();
    let Some(first) = values.next() else {
        return f64::NAN;
    };
    let mut sum = Sum::of(first);
    let mut count = 1.0;
    let mut moved = false;
    for value in values {
        let before = count;
        count += 1.0;
        if !moved {
            let next = sum.plus(value);
            if !next.total.is_infinite() {
                sum = next;
                continue;
            }
            moved = true;
            sum = Sum {
                total: sum.total / before,
                rest: sum.rest / before,
            };
        }
        sum = sum.times(before / count).plus(value / count);
    }
    if moved {
        sum.value()
    } else {
        sum.total / count + sum.rest / count
    }
}

/// The smallest of `values`, or the largest where it is `falling`. What is
/// no number is passed over where there is one.
pub(crate) fn extreme(values: impl IntoIterator<Item = f64>, falling: bool) -> f64 {
    values.into_iter().fold(f64::NAN, |held, value| {
        let better = if falling { held < value } else { held > value };
        if better || held.is_nan() { value } else { held }
    })
}

/// The quantile `quantile` of `values`, which are put in order for it.
pub(crate) fn quantile(quantile: f64, values: &mut [f64]) -> f64 {
    if values.is_empty() || quantile.is_nan() {
        return f64::NAN;
    }
    if quantile < 0.0 {
        return f64::NEG_INFINITY;
    }
    if quantile > 1.0 {
        return f64::INFINITY;
    }
    // What is no number is below every one that is.
    values.sort_by(|one, other| ranked(*other, *one, true));
    let rank = quantile * counted(values.len().saturating_sub(1));
    let below = whole(rank)
        .and_then(|rank| usize::try_from(rank).ok())
        .unwrap_or_default();
    let at = |place: usize| values.get(place).copied();
    let lower = at(below).unwrap_or(f64::NAN);
    let weight = rank - rank.floor();
    match at(below.saturating_add(1)) {
        Some(upper) if weight > 0.0 && lower.to_bits() != upper.to_bits() => {
            lower * (1.0 - weight) + upper * weight
        }
        _ => lower,
    }
}

/// What `by` answers for the values of one group, `parameter` being which
/// quantile. The few that keep series or count values are worked out where
/// the series are.
pub(crate) fn together(by: Aggregator, values: &mut [f64], parameter: f64) -> f64 {
    let each = values.iter().copied();
    match by {
        Aggregator::Sum => added(each).value(),
        Aggregator::Average => mean(each),
        Aggregator::Least => extreme(each, false),
        Aggregator::Most => extreme(each, true),
        Aggregator::Group => 1.0,
        Aggregator::Deviation => variance(each).sqrt(),
        Aggregator::Variance => variance(each),
        Aggregator::Quantile => quantile(parameter, values),
        Aggregator::Count | Aggregator::CountValues | Aggregator::Top | Aggregator::Bottom => {
            counted(values.len())
        }
    }
}

/// The variance of `values`, by Welford's method.
fn variance(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut count = 0.0;
    let mut mean = 0.0;
    let mut squares = 0.0;
    for value in values {
        count += 1.0;
        if count <= 1.0 {
            mean = value;
            // An infinite value has no distance to itself.
            squares = if value.is_finite() { 0.0 } else { f64::NAN };
            continue;
        }
        let away = value - mean;
        mean += away / count;
        squares += away * (value - mean);
    }
    squares / count
}

#[cfg(test)]
mod tests;

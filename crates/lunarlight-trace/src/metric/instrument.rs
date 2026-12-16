//! The instruments a meter hands out, a counter and a histogram, and what
//! each keeps of a point it is told through its meter: the series of its
//! attributes, or the one that says it overflowed where it has no room.

use std::fmt;
use std::sync::Arc;

use super::{Counted, MeterInner, Series, Shape};
use crate::attribute::{Attribute, Value};

/// What an instrument keeps its values through: its meter, and its name.
#[derive(Clone)]
pub(super) struct Handle {
    pub(super) meter: Arc<MeterInner>,
    pub(super) name: String,
}

impl Handle {
    /// Changes what the instrument holds of `told`, as `change` says, where
    /// it has room for the set, and of the set that says it overflowed
    /// where it has none. `None` where its meter holds no instrument of its
    /// name, which it always does: a handle is made of an instrument its
    /// meter holds, which it never lets go of.
    fn record(
        &self,
        told: Vec<(String, Value)>,
        change: impl FnOnce(&mut Shape, Vec<Attribute>),
    ) -> Option<()> {
        let attributes = self.meter.attributes(told);
        let mut kept = self.meter.kept();
        let instrument = kept
            .instruments
            .iter_mut()
            .find(|held| held.name == self.name)?;
        let most = self.meter.limits.most_series();
        let held = instrument.shape.holds(&attributes);
        let attributes = if held || instrument.shape.series() < most.saturating_sub(1) {
            attributes
        } else {
            self.meter.overflow()
        };
        change(&mut instrument.shape, attributes);
        Some(())
    }
}

impl Shape {
    /// How many sets of attributes it holds.
    fn series(&self) -> usize {
        match self {
            Self::Counter(series) => series.len(),
            Self::Histogram { series, .. } => series.len(),
        }
    }

    /// Whether it holds the set `attributes`.
    fn holds(&self, attributes: &[Attribute]) -> bool {
        match self {
            Self::Counter(series) => series.iter().any(|held| held.attributes == attributes),
            Self::Histogram { series, .. } => {
                series.iter().any(|held| held.attributes == attributes)
            }
        }
    }
}

/// Changes the series of `attributes` among `series` as `change` says,
/// added holding `empty` where there is none.
fn tell<T: Clone>(
    series: &mut Vec<Series<T>>,
    attributes: Vec<Attribute>,
    empty: &T,
    change: impl FnOnce(&mut Series<T>),
) {
    if let Some(held) = series.iter_mut().find(|held| held.attributes == attributes) {
        change(held);
        return;
    }
    let mut new = Series {
        attributes,
        whole: empty.clone(),
        since: None,
    };
    change(&mut new);
    series.push(new);
}

/// A sum that only ever grows, told by its attributes: as many requests
/// answered, as many bytes sent.
///
/// Cloning one is cheap; each clone counts into the same sum.
#[derive(Clone)]
pub struct Counter(pub(super) Handle);

impl Counter {
    /// Adds `value` to the sum of the set `attributes`, each passed through
    /// the meter's redactor.
    pub fn add<K, V>(&self, value: u64, attributes: impl IntoIterator<Item = (K, V)>)
    where
        K: Into<String>,
        V: Into<Value>,
    {
        let told = told(attributes);
        self.0.record(told, |shape, attributes| {
            if let Shape::Counter(series) = shape {
                tell(series, attributes, &0, |series| {
                    series.whole = series.whole.saturating_add(value);
                    series.since = Some(series.since.unwrap_or(0).saturating_add(value));
                });
            }
        });
    }
}

/// Its name: what it counted is its meter's.
impl fmt::Debug for Counter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Counter").field(&self.0.name).finish()
    }
}

/// What is measured of each piece of work, told by its attributes, in
/// buckets: how long a request took, how large a body was.
///
/// Cloning one is cheap; each clone counts into the same buckets.
#[derive(Clone)]
pub struct Histogram(pub(super) Handle);

impl Histogram {
    /// Counts `value` in the buckets of the set `attributes`, each passed
    /// through the meter's redactor. A value that is no number, or is
    /// infinite, is none a sum can hold, and is passed over.
    pub fn record<K, V>(&self, value: f64, attributes: impl IntoIterator<Item = (K, V)>)
    where
        K: Into<String>,
        V: Into<Value>,
    {
        if !value.is_finite() {
            return;
        }
        let told = told(attributes);
        self.0.record(told, |shape, attributes| {
            if let Shape::Histogram { bounds, series } = shape {
                tell(series, attributes, &Counted::none(bounds), |series| {
                    series.whole.count(bounds, value);
                    series
                        .since
                        .get_or_insert_with(|| Counted::none(bounds))
                        .count(bounds, value);
                });
            }
        });
    }
}

/// Its name: what it counted is its meter's.
impl fmt::Debug for Histogram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Histogram").field(&self.0.name).finish()
    }
}

/// `attributes` as a list of keys and values.
fn told<K, V>(attributes: impl IntoIterator<Item = (K, V)>) -> Vec<(String, Value)>
where
    K: Into<String>,
    V: Into<Value>,
{
    attributes
        .into_iter()
        .map(|(key, value)| (key.into(), value.into()))
        .collect()
}

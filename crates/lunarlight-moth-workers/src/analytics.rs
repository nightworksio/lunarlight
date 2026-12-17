//! A meter's points as Workers Analytics Engine's data points: plain code,
//! which the tests run natively, and which `Analytics` hands a dataset's
//! `writeDataPoint` on a Worker.
//!
//! A data point is what one point of a metric counted since the meter was
//! last read: Analytics Engine sums the points it is written in its
//! queries, so a meter written to it counts delta points, and a cumulative
//! one, whose every point counts everything so far, would be summed into
//! nonsense and is refused.
//!
//! Each point is written as one data point:
//!
//! - its one index, `index1`, is the metric's name, which a query samples
//!   by and filters on;
//! - its blobs, `blob1` onwards, are the point's attributes, sorted by
//!   their keys, each written `key=value`, so that a blob names what it
//!   holds whichever attributes a point has: a text as it is, a whole
//!   number in decimal, `true` or `false`, and a double as ECMAScript
//!   writes it, `NaN`, `Infinity` or `-Infinity` where it is no number;
//! - its doubles, `double1` onwards, are a counter's value alone, or a
//!   histogram's count, its sum and how many values fell in each bucket,
//!   in the order of its bounds, the last past the last bound.
//!
//! Analytics Engine keeps a data point of one index of at most 96 bytes,
//! at most 20 blobs of at most 16 KiB in all, and at most 20 doubles. A
//! metric that does not fit, such as a histogram of more than 17 bounds,
//! whose count, sum and buckets are more than 20 doubles, is refused whole,
//! each of its points, rather than cut: a histogram without its last
//! buckets, or a point without some of its attributes, counts what was not
//! counted.

use std::fmt;

use lunarlight_trace::{Attribute, Data, Metric, Number, Temporality, Value};

/// The most bytes of a data point's index.
pub const MOST_INDEX: usize = 96;

/// The most blobs of a data point.
pub const MOST_BLOBS: usize = 20;

/// The most bytes of a data point's blobs, in all.
pub const MOST_BLOB_BYTES: usize = 16 * 1024;

/// The most doubles of a data point.
pub const MOST_DOUBLES: usize = 20;

/// The most data points one invocation of a Worker writes.
pub const MOST_POINTS: usize = 250;

/// A point of a metric, as Analytics Engine's `writeDataPoint` takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct DataPoint {
    index: String,
    blobs: Vec<String>,
    doubles: Vec<f64>,
}

impl DataPoint {
    /// Its one index: the metric's name.
    #[must_use]
    pub fn index(&self) -> &str {
        &self.index
    }

    /// Its blobs: the point's attributes, sorted by their keys, each
    /// `key=value`.
    #[must_use]
    pub fn blobs(&self) -> &[String] {
        &self.blobs
    }

    /// Its doubles: a counter's value, or a histogram's count, sum and
    /// buckets.
    #[must_use]
    pub fn doubles(&self) -> &[f64] {
        &self.doubles
    }
}

/// Why a metric's points are not written: what Analytics Engine would not
/// keep, or would keep as other than they are. Each names the metric, and
/// never an attribute's value.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unwritable {
    /// Its points are cumulative, which Analytics Engine would sum.
    Cumulative {
        /// The metric's name.
        metric: String,
    },
    /// Its name is longer than [`MOST_INDEX`] bytes.
    IndexTooLong {
        /// The metric's name.
        metric: String,
    },
    /// A point has more than [`MOST_BLOBS`] attributes.
    TooManyBlobs {
        /// The metric's name.
        metric: String,
    },
    /// A point's attributes are more than [`MOST_BLOB_BYTES`] bytes.
    BlobsTooLong {
        /// The metric's name.
        metric: String,
    },
    /// A point is more than [`MOST_DOUBLES`] doubles: a histogram of more
    /// than 17 bounds.
    TooManyDoubles {
        /// The metric's name.
        metric: String,
    },
    /// An attribute's key holds a `=`, which a blob could not be read
    /// back from.
    Key {
        /// The metric's name.
        metric: String,
    },
    /// The metric, or an attribute's value, is of a kind this crate does
    /// not know how to write.
    Shape {
        /// The metric's name.
        metric: String,
    },
}

impl Unwritable {
    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Cumulative { .. } => "cumulative",
            Self::IndexTooLong { .. } => "index_too_long",
            Self::TooManyBlobs { .. } => "too_many_blobs",
            Self::BlobsTooLong { .. } => "blobs_too_long",
            Self::TooManyDoubles { .. } => "too_many_doubles",
            Self::Key { .. } => "key",
            Self::Shape { .. } => "shape",
        }
    }

    /// The name of the metric it refuses.
    #[must_use]
    pub fn metric(&self) -> &str {
        match self {
            Self::Cumulative { metric }
            | Self::IndexTooLong { metric }
            | Self::TooManyBlobs { metric }
            | Self::BlobsTooLong { metric }
            | Self::TooManyDoubles { metric }
            | Self::Key { metric }
            | Self::Shape { metric } => metric,
        }
    }
}

impl fmt::Display for Unwritable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let why = match self {
            Self::Cumulative { .. } => {
                "its points are cumulative, which Analytics Engine would sum"
            }
            Self::IndexTooLong { .. } => "its name is longer than the 96 bytes of an index",
            Self::TooManyBlobs { .. } => "a point has more than 20 attributes",
            Self::BlobsTooLong { .. } => "a point's attributes are longer than 16 KiB",
            Self::TooManyDoubles { .. } => {
                "a point is more than 20 doubles, as a histogram of more than 17 bounds is"
            }
            Self::Key { .. } => "an attribute's key holds `=`",
            Self::Shape { .. } => "it is of a kind no data point is written of",
        };
        write!(
            f,
            "the metric `{}` is not written to Analytics Engine: {why}",
            self.metric()
        )
    }
}

impl std::error::Error for Unwritable {}

/// The meter handed to `Analytics` counts cumulative points, which
/// Analytics Engine would sum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cumulative;

impl fmt::Display for Cumulative {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "a meter written to Analytics Engine counts delta points, as Analytics Engine sums them, and this one counts cumulative ones",
        )
    }
}

impl std::error::Error for Cumulative {}

/// Each point of `metric` as a data point, in the order the metric holds
/// them.
///
/// # Errors
///
/// [`Unwritable`] where any of its points is not one Analytics Engine
/// keeps as it is: none is written then.
pub fn data_points(metric: &Metric) -> Result<Vec<DataPoint>, Unwritable> {
    let name = metric.name();
    let refused = |made: fn(String) -> Unwritable| made(name.to_owned());
    if name.len() > MOST_INDEX {
        return Err(refused(|metric| Unwritable::IndexTooLong { metric }));
    }
    let cumulative = || refused(|metric| Unwritable::Cumulative { metric });
    let point = |attributes: &[Attribute], doubles: Vec<f64>| -> Result<DataPoint, Unwritable> {
        if doubles.len() > MOST_DOUBLES {
            return Err(refused(|metric| Unwritable::TooManyDoubles { metric }));
        }
        Ok(DataPoint {
            index: name.to_owned(),
            blobs: blobs(name, attributes)?,
            doubles,
        })
    };
    match metric.data() {
        Data::Sum {
            temporality: Temporality::Delta,
            points,
            ..
        } => points
            .iter()
            .map(|counted| {
                let value = match counted.value() {
                    Number::Int(value) => double(&value),
                    Number::Double(value) => value,
                    _ => return Err(refused(|metric| Unwritable::Shape { metric })),
                };
                point(counted.attributes(), vec![value])
            })
            .collect(),
        Data::Histogram {
            temporality: Temporality::Delta,
            points,
        } => points
            .iter()
            .map(|counted| {
                let held = counted.counted();
                let doubles = [double(&held.count), held.sum]
                    .into_iter()
                    .chain(held.buckets.iter().map(double))
                    .collect();
                point(counted.attributes(), doubles)
            })
            .collect(),
        Data::Sum { .. } | Data::Histogram { .. } => Err(cumulative()),
        _ => Err(refused(|metric| Unwritable::Shape { metric })),
    }
}

/// What one invocation writes of a meter's metrics, and what it refuses.
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Batch {
    /// The data points written, in the order of their metrics.
    pub(crate) points: Vec<DataPoint>,
    /// What is refused, in the same order.
    pub(crate) refused: Vec<Refused>,
}

/// Points refused, with the line of the console that says why.
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Refused {
    /// How many points.
    pub(crate) points: usize,
    /// Why, as the console is told.
    pub(crate) line: String,
}

/// The data points of `metrics` that one invocation writes, at most
/// [`MOST_POINTS`], as the runtime takes no more: a metric no data point
/// holds is refused whole, and the points past the most are refused, each
/// with a line that says why, rather than dropped unseen.
#[cfg(any(test, all(target_family = "wasm", target_os = "unknown")))]
pub(crate) fn batch(metrics: &[Metric]) -> Batch {
    let mut batch = Batch::default();
    for metric in metrics {
        let points = match data_points(metric) {
            Ok(points) => points,
            Err(unwritable) => {
                batch.refused.push(Refused {
                    points: metric.points(),
                    line: format!("lunarlight-moth-workers: {unwritable}"),
                });
                continue;
            }
        };
        let left = MOST_POINTS.saturating_sub(batch.points.len());
        let past = points.len().saturating_sub(left);
        if past > 0 {
            batch.refused.push(Refused {
                points: past,
                line: format!(
                    "lunarlight-moth-workers: {past} points of the metric `{}` are not written to Analytics Engine: an invocation writes {MOST_POINTS} at most",
                    metric.name()
                ),
            });
        }
        batch.points.extend(points.into_iter().take(left));
    }
    batch
}

/// The whole number `value` as the double nearest it, as Analytics Engine
/// keeps every number: exact up to 2^53, past any count a Worker reaches
/// between two reads of its meter. It is read from its digits, which
/// rounds it to the nearest as a cast does, with no cast to lose it.
fn double(value: &impl ToString) -> f64 {
    value.to_string().parse().unwrap_or(f64::MAX)
}

/// The blobs of a point of the metric `name` told by `attributes`: each
/// `key=value`, sorted by its key.
fn blobs(name: &str, attributes: &[Attribute]) -> Result<Vec<String>, Unwritable> {
    let refused = |made: fn(String) -> Unwritable| made(name.to_owned());
    if attributes.len() > MOST_BLOBS {
        return Err(refused(|metric| Unwritable::TooManyBlobs { metric }));
    }
    let mut sorted: Vec<&Attribute> = attributes.iter().collect();
    sorted.sort_by(|one, other| one.key().cmp(other.key()));
    let mut written = Vec::with_capacity(sorted.len());
    let mut bytes: usize = 0;
    for attribute in sorted {
        if attribute.key().contains('=') {
            return Err(refused(|metric| Unwritable::Key { metric }));
        }
        let value = text(attribute.value())
            .ok_or_else(|| refused(|metric| Unwritable::Shape { metric }))?;
        let blob = format!("{}={value}", attribute.key());
        bytes = bytes.saturating_add(blob.len());
        if bytes > MOST_BLOB_BYTES {
            return Err(refused(|metric| Unwritable::BlobsTooLong { metric }));
        }
        written.push(blob);
    }
    Ok(written)
}

/// `value` as a blob writes it, or `None` for a kind it does not know.
fn text(value: &Value) -> Option<String> {
    Some(match value {
        Value::Text(text) => text.clone(),
        Value::Bool(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::Double(value) => lunarlight_json::number(*value).unwrap_or_else(|| {
            if value.is_nan() {
                "NaN".to_owned()
            } else if value.is_sign_negative() {
                "-Infinity".to_owned()
            } else {
                "Infinity".to_owned()
            }
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests;

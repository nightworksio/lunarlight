//! Metrics written as Prometheus' text exposition format, version 0.0.4,
//! for a native process that a Prometheus server scrapes.
//!
//! The text is `lunarlight-exposition`'s, the one writer of the format:
//! this says which family each metric is. A name is written as Prometheus
//! reads one, each character it does not take, such as the `.`
//! OpenTelemetry's names hold, a `_`. A counter's samples are named with
//! `_total` after, as OpenTelemetry writes a monotonic sum for Prometheus; a
//! sum that may fall is a gauge. A histogram's buckets are written as
//! Prometheus counts them, each holding every value at most its bound, with
//! `+Inf` last. A number is written as ECMAScript writes it, so that every
//! language writes the same text, and one that is no number or is infinite
//! as Prometheus spells it.
//!
//! A metric whose family Prometheus would refuse is left out, so that the
//! rest are still scraped: one with no name, one whose name is written as an
//! earlier metric's, or one with an attribute written `__name__` or with no
//! name. Prometheus takes nothing of a text with one such family.

use lunarlight_exposition::{Family, MetricType, Part, Sample, Writing, name, number};

use crate::attribute::{Attribute, Value};
use crate::metric::{Data, HistogramPoint, Metric, Number};

/// The media type of what [`text`] writes.
pub const CONTENT_TYPE: &str = Writing::text().content_type();

/// `metrics` as Prometheus' text, each metric's lines together, a line
/// feed after each line. Prometheus reads every counter as counted from
/// when the process started, so the points handed over are cumulative, as
/// `Meter::cumulative` reads them whatever the meter's temporality. A
/// metric Prometheus would refuse is left out.
#[must_use]
pub fn text(metrics: &[Metric]) -> String {
    let mut families: Vec<Family> = metrics.iter().map(family).collect();
    loop {
        match Writing::text().write(&families) {
            Ok(text) => return text,
            // Each refusal names one of the families, which is left out, so
            // each pass writes one fewer.
            Err(refused) => {
                let mut place = 0_usize;
                families.retain(|_| {
                    let kept = place != refused.family();
                    place = place.saturating_add(1);
                    kept
                });
            }
        }
    }
}

/// `metric` as the family it is to Prometheus.
fn family(metric: &Metric) -> Family {
    let base = name::metric(metric.name());
    let family = match metric.data() {
        Data::Sum {
            monotonic, points, ..
        } => {
            let family = if !*monotonic {
                Family::new(base, MetricType::Gauge)
            } else if base.ends_with(Part::Total.suffix()) {
                Family::new(base, MetricType::Counter)
            } else {
                let total = format!("{base}{}", Part::Total.suffix());
                Family::new(total, MetricType::Counter)
            };
            points.iter().fold(family, |family, point| {
                let sample = match point.value() {
                    Number::Int(value) => Sample::new(Part::Value, value),
                    Number::Double(value) => Sample::new(Part::Value, value),
                };
                family.sample(labelled(sample, point.attributes()))
            })
        }
        Data::Histogram { points, .. } => points
            .iter()
            .flat_map(counted)
            .fold(Family::new(base, MetricType::Histogram), Family::sample),
    };
    family.help(metric.description())
}

/// The samples of a histogram's `point`: its buckets, each with every value
/// at most its bound, its sum and its count.
fn counted(point: &HistogramPoint) -> Vec<Sample> {
    let counted = point.counted();
    let of = |part, value: lunarlight_exposition::Value| {
        labelled(Sample::new(part, value), point.attributes())
    };
    let mut below = 0_u64;
    let bounds = point.bounds().iter().copied().chain([f64::INFINITY]);
    let mut samples: Vec<Sample> = bounds
        .zip(&counted.buckets)
        .map(|(bound, count)| {
            below = below.saturating_add(*count);
            of(Part::Bucket, below.into()).label("le", spelled(bound))
        })
        .collect();
    samples.push(of(Part::Sum, counted.sum.into()));
    samples.push(of(Part::Count, counted.count.into()));
    samples
}

/// `sample` with `attributes` as its labels.
fn labelled(sample: Sample, attributes: &[Attribute]) -> Sample {
    attributes.iter().fold(sample, |sample, attribute| {
        sample.label(attribute.key(), shown(attribute.value()))
    })
}

/// `value` as a label's value is written.
fn shown(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        Value::Bool(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::Double(value) => spelled(*value),
        Value::List(_) => value.text(),
    }
}

/// The double `value` as Prometheus reads it.
fn spelled(value: f64) -> String {
    lunarlight_json::number(value).unwrap_or_else(|| number::general(value))
}

#[cfg(test)]
mod tests;

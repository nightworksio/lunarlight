//! Metrics written as Prometheus' text exposition format, version 0.0.4,
//! for a native process that a Prometheus server scrapes.
//!
//! A name is written as Prometheus reads one: each character it does not
//! take, such as the `.` OpenTelemetry's names hold, is a `_`, and one that
//! begins with a digit begins with a `_` before it. A counter's samples are
//! named with `_total` after, as OpenTelemetry writes a monotonic sum for
//! Prometheus; a sum that may fall is a gauge. A histogram's buckets are
//! written as Prometheus counts them, each holding every value at most its
//! bound, with `+Inf` last. A number is written as ECMAScript writes it,
//! so that every language writes the same text, and one that is no number
//! or is infinite as Prometheus spells it.

use std::fmt::Write as _;

use crate::attribute::{Attribute, Value};
use crate::metric::{Data, Metric, Number};

/// The media type of what [`text`] writes.
pub const CONTENT_TYPE: &str = "text/plain; version=0.0.4; charset=utf-8";

/// `metrics` as Prometheus' text, each metric's lines together, a line
/// feed after each line. Prometheus reads every counter as counted from
/// when the process started, so the points handed over are cumulative, as
/// `Meter::cumulative` reads them whatever the meter's temporality.
#[must_use]
pub fn text(metrics: &[Metric]) -> String {
    let mut out = String::new();
    for metric in metrics {
        let base = name(metric.name());
        match metric.data() {
            Data::Sum {
                monotonic, points, ..
            } => {
                let (named, kind) = if *monotonic {
                    let total = if base.ends_with("_total") {
                        base.clone()
                    } else {
                        format!("{base}_total")
                    };
                    (total, "counter")
                } else {
                    (base, "gauge")
                };
                head(&mut out, &named, metric.description(), kind);
                for point in points {
                    out.push_str(&named);
                    labels(&mut out, point.attributes(), None);
                    out.push(' ');
                    match point.value() {
                        Number::Int(value) => {
                            let _ = write!(out, "{value}");
                        }
                        Number::Double(value) => double(&mut out, value),
                    }
                    out.push('\n');
                }
            }
            Data::Histogram { points, .. } => {
                head(&mut out, &base, metric.description(), "histogram");
                for point in points {
                    let counted = point.counted();
                    let mut below = 0_u64;
                    let bounds = point.bounds().iter().map(|bound| Some(*bound));
                    for (bound, count) in bounds.chain([None]).zip(&counted.buckets) {
                        below = below.saturating_add(*count);
                        let le = bound.map_or_else(
                            || "+Inf".to_owned(),
                            |bound| {
                                let mut le = String::new();
                                double(&mut le, bound);
                                le
                            },
                        );
                        let _ = write!(out, "{base}_bucket");
                        labels(&mut out, point.attributes(), Some(&le));
                        let _ = writeln!(out, " {below}");
                    }
                    let _ = write!(out, "{base}_sum");
                    labels(&mut out, point.attributes(), None);
                    out.push(' ');
                    double(&mut out, counted.sum);
                    let _ = write!(out, "\n{base}_count");
                    labels(&mut out, point.attributes(), None);
                    let _ = writeln!(out, " {}", counted.count);
                }
            }
        }
    }
    out
}

/// The lines that say what a metric is: its help, where it has any, and
/// its type.
fn head(out: &mut String, name: &str, description: &str, kind: &str) {
    if !description.is_empty() {
        let help = description.replace('\\', "\\\\").replace('\n', "\\n");
        let _ = writeln!(out, "# HELP {name} {help}");
    }
    let _ = writeln!(out, "# TYPE {name} {kind}");
}

/// `attributes` as a sample's labels, `le` among them where a bucket has
/// one, written onto the end of `out`; nothing where there are none.
/// Attributes whose keys are written alike are one label, their values
/// joined by `;` in the order of their keys, as OpenTelemetry joins them.
fn labels(out: &mut String, attributes: &[Attribute], le: Option<&str>) {
    let mut joined: Vec<(String, String)> = Vec::new();
    for attribute in attributes {
        let key = label(attribute.key());
        let value = shown(attribute.value());
        match joined.iter_mut().find(|(held, _)| *held == key) {
            Some((_, held)) => {
                held.push(';');
                held.push_str(&value);
            }
            None => joined.push((key, value)),
        }
    }
    joined.extend(le.map(|le| ("le".to_owned(), le.to_owned())));
    if joined.is_empty() {
        return;
    }
    out.push('{');
    for (place, (key, value)) in joined.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        let escaped = value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n");
        let _ = write!(out, "{key}=\"{escaped}\"");
    }
    out.push('}');
}

/// `value` as a label's value is written.
fn shown(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        Value::Bool(value) => value.to_string(),
        Value::Int(value) => value.to_string(),
        Value::Double(value) => {
            let mut out = String::new();
            double(&mut out, *value);
            out
        }
        Value::List(_) => value.text(),
    }
}

/// `text` as a metric's name: each character but a letter, a digit, `_`
/// and `:` written as `_`, and a `_` before a digit that begins it.
fn name(text: &str) -> String {
    written(text, |character| {
        character.is_ascii_alphanumeric() || matches!(character, '_' | ':')
    })
}

/// `text` as a label's name: each character but a letter, a digit and `_`
/// written as `_`, and a `_` before a digit that begins it.
fn label(text: &str) -> String {
    written(text, |character| {
        character.is_ascii_alphanumeric() || character == '_'
    })
}

/// `text`, each character `taken` does not take written as `_`, with a `_`
/// before a digit that begins it.
fn written(text: &str, taken: impl Fn(char) -> bool) -> String {
    let mut out: String = text
        .chars()
        .map(|character| if taken(character) { character } else { '_' })
        .collect();
    if out.starts_with(|first: char| first.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// The double `value` as Prometheus reads it, onto the end of `out`.
fn double(out: &mut String, value: f64) {
    match lunarlight_json::number(value) {
        Some(digits) => out.push_str(&digits),
        None if value.is_nan() => out.push_str("NaN"),
        None if value.is_sign_positive() => out.push_str("+Inf"),
        None => out.push_str("-Inf"),
    }
}

#[cfg(test)]
mod tests;

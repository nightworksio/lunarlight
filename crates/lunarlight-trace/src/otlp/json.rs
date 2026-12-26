//! What a service says of its work written as an OTLP export in JSON, as
//! OTLP over HTTP carries it: its spans, its metrics and its logs.
//!
//! Ids are written as hexadecimal digits and the enums as their numbers,
//! as OTLP's JSON has them, and a 64-bit integer as its digits in a string,
//! as proto3's JSON writes one. A field that holds its default is left
//! out. A double is written as ECMAScript writes it, and one that is no
//! number as the name proto3's JSON gives it, in a string.

use std::fmt::Write as _;

use lunarlight_json::quote_into;

use crate::attribute::{Attribute, Value, unfinite};
use crate::log::LogRecord;
use crate::metric::{Data, HistogramPoint, Metric, Number, NumberPoint};
use crate::otlp::{Resource, Scope};
use crate::span::{SpanRecord, Status};

/// The flag of a span's flags that says whether its parent's remoteness is
/// known, which it always is here.
pub(crate) const KNOWS_REMOTE: u32 = 0x100;

/// The flag of a span's flags that says its parent is another service's.
pub(crate) const REMOTE: u32 = 0x200;

/// `spans` of the service `resource` says, written down by `scope`, as one
/// export of traces: one resource, one scope, and the spans in their order.
#[must_use]
pub fn traces(resource: &Resource, scope: &Scope, spans: &[SpanRecord]) -> String {
    let mut out = String::from(r#"{"resourceSpans":[{"#);
    write_resource(&mut out, resource);
    out.push_str(r#","scopeSpans":[{"#);
    write_scope(&mut out, scope);
    out.push_str(r#","spans":["#);
    for (place, span) in spans.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        write_span(&mut out, span);
    }
    out.push_str("]}]}]}");
    out
}

/// `metrics` of the service `resource` says, read by `scope`, as one export
/// of metrics: one resource, one scope, and the metrics in their order.
#[must_use]
pub fn metrics(resource: &Resource, scope: &Scope, metrics: &[Metric]) -> String {
    let mut out = String::from(r#"{"resourceMetrics":[{"#);
    write_resource(&mut out, resource);
    out.push_str(r#","scopeMetrics":[{"#);
    write_scope(&mut out, scope);
    out.push_str(r#","metrics":["#);
    for (place, metric) in metrics.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        write_metric(&mut out, metric);
    }
    out.push_str("]}]}]}");
    out
}

/// `metric`, written onto the end of `out`.
fn write_metric(out: &mut String, metric: &Metric) {
    out.push_str(r#"{"name":"#);
    quote_into(out, metric.name());
    if !metric.description().is_empty() {
        out.push_str(r#","description":"#);
        quote_into(out, metric.description());
    }
    if !metric.unit().is_empty() {
        out.push_str(r#","unit":"#);
        quote_into(out, metric.unit());
    }
    match metric.data() {
        Data::Sum {
            temporality,
            monotonic,
            points,
        } => {
            out.push_str(r#","sum":{"dataPoints":["#);
            for (place, point) in points.iter().enumerate() {
                if place > 0 {
                    out.push(',');
                }
                write_number(out, point);
            }
            let _ = write!(
                out,
                r#"],"aggregationTemporality":{}"#,
                temporality.number()
            );
            if *monotonic {
                out.push_str(r#","isMonotonic":true"#);
            }
            out.push('}');
        }
        Data::Histogram {
            temporality,
            points,
        } => {
            out.push_str(r#","histogram":{"dataPoints":["#);
            for (place, point) in points.iter().enumerate() {
                if place > 0 {
                    out.push(',');
                }
                write_histogram(out, point);
            }
            let _ = write!(
                out,
                r#"],"aggregationTemporality":{}}}"#,
                temporality.number()
            );
        }
    }
    out.push('}');
}

/// The attributes of a point, where it has any, written onto the end of
/// `out` after a comma.
fn point_attributes(out: &mut String, list: &[Attribute]) {
    if !list.is_empty() {
        out.push_str(r#","attributes":"#);
        attributes(out, list);
    }
}

/// `point`, written onto the end of `out`.
fn write_number(out: &mut String, point: &NumberPoint) {
    let _ = write!(
        out,
        r#"{{"startTimeUnixNano":"{}","timeUnixNano":"{}""#,
        point.start(),
        point.time()
    );
    match point.value() {
        Number::Int(value) => {
            let _ = write!(out, r#","asInt":"{value}""#);
        }
        Number::Double(value) => {
            out.push_str(r#","asDouble":"#);
            double(out, value);
        }
    }
    point_attributes(out, point.attributes());
    out.push('}');
}

/// `point`, written onto the end of `out`. Its sum is written whatever it
/// is, as a field marked `optional` is; its least and its most where it
/// counted any value.
fn write_histogram(out: &mut String, point: &HistogramPoint) {
    let counted = point.counted();
    let _ = write!(
        out,
        r#"{{"startTimeUnixNano":"{}","timeUnixNano":"{}","count":"{}","sum":"#,
        point.start(),
        point.time(),
        counted.count
    );
    double(out, counted.sum);
    out.push_str(r#","bucketCounts":["#);
    for (place, count) in counted.buckets.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        let _ = write!(out, r#""{count}""#);
    }
    out.push_str(r#"],"explicitBounds":["#);
    for (place, bound) in point.bounds().iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        double(out, *bound);
    }
    out.push(']');
    point_attributes(out, point.attributes());
    if let Some(min) = counted.min {
        out.push_str(r#","min":"#);
        double(out, min);
    }
    if let Some(max) = counted.max {
        out.push_str(r#","max":"#);
        double(out, max);
    }
    out.push('}');
}

/// `records` of the service `resource` says, written by `scope`, as one
/// export of logs: one resource, one scope, and the records in their order.
#[must_use]
pub fn logs(resource: &Resource, scope: &Scope, records: &[LogRecord]) -> String {
    let mut out = String::from(r#"{"resourceLogs":[{"#);
    write_resource(&mut out, resource);
    out.push_str(r#","scopeLogs":[{"#);
    write_scope(&mut out, scope);
    out.push_str(r#","logRecords":["#);
    for (place, record) in records.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        write_log(&mut out, record);
    }
    out.push_str("]}]}]}");
    out
}

/// `record`, written onto the end of `out`. It was observed as it was
/// written, so both its times are the one it was written at.
fn write_log(out: &mut String, record: &LogRecord) {
    let severity = record.severity();
    let _ = write!(
        out,
        r#"{{"timeUnixNano":"{time}","observedTimeUnixNano":"{time}","severityNumber":{},"severityText":"{}","body":"#,
        severity.number(),
        severity.text(),
        time = record.time(),
    );
    value(out, &Value::Text(record.body().to_owned()));
    if !record.attributes().is_empty() {
        out.push_str(r#","attributes":"#);
        attributes(out, record.attributes());
    }
    if record.dropped() > 0 {
        let _ = write!(out, r#","droppedAttributesCount":{}"#, record.dropped());
    }
    if record.flags() > 0 {
        let _ = write!(out, r#","flags":{}"#, record.flags());
    }
    if let (Some(trace), Some(span)) = (record.trace_id(), record.span_id()) {
        let _ = write!(out, r#","traceId":"{trace}","spanId":"{span}""#);
    }
    out.push('}');
}

/// `"resource":{…}`, written onto the end of `out`.
pub(crate) fn write_resource(out: &mut String, resource: &Resource) {
    out.push_str(r#""resource":{"attributes":"#);
    attributes(out, resource.attributes());
    out.push('}');
}

/// `"scope":{…}`, written onto the end of `out`.
pub(crate) fn write_scope(out: &mut String, scope: &Scope) {
    out.push_str(r#""scope":{"name":"#);
    quote_into(out, scope.name());
    if let Some(version) = scope.version_said() {
        out.push_str(r#","version":"#);
        quote_into(out, version);
    }
    out.push('}');
}

/// The flags OTLP writes of `span`: the trace's own, and whether its
/// parent is another service's, which is always known here.
pub(crate) fn span_flags(span: &SpanRecord) -> u32 {
    // The trace's flags are a byte, below the bit that says the parent is known.
    let mut flags = KNOWS_REMOTE + u32::from(span.context().flags());
    if span.parent_is_remote() {
        flags |= REMOTE;
    }
    flags
}

/// `span`, written onto the end of `out`.
fn write_span(out: &mut String, span: &SpanRecord) {
    let context = span.context();
    let _ = write!(
        out,
        r#"{{"traceId":"{}","spanId":"{}""#,
        context.trace_id(),
        context.span_id()
    );
    if !context.state().is_empty() {
        out.push_str(r#","traceState":"#);
        quote_into(out, &context.state().to_string());
    }
    if let Some(parent) = span.parent() {
        let _ = write!(out, r#","parentSpanId":"{parent}""#);
    }
    let _ = write!(out, r#","flags":{},"name":"#, span_flags(span));
    quote_into(out, span.name());
    let _ = write!(
        out,
        r#","kind":{},"startTimeUnixNano":"{}","endTimeUnixNano":"{}""#,
        span.kind().number(),
        span.start(),
        span.end()
    );
    if !span.attributes().is_empty() {
        out.push_str(r#","attributes":"#);
        attributes(out, span.attributes());
    }
    if span.dropped() > 0 {
        let _ = write!(out, r#","droppedAttributesCount":{}"#, span.dropped());
    }
    match span.status() {
        Status::Unset => {}
        Status::Error(words) if !words.is_empty() => {
            out.push_str(r#","status":{"message":"#);
            quote_into(out, words);
            let _ = write!(out, r#","code":{}}}"#, span.status().number());
        }
        status => {
            let _ = write!(out, r#","status":{{"code":{}}}"#, status.number());
        }
    }
    out.push('}');
}

/// `list`, written onto the end of `out` as OTLP's list of key and value.
pub(crate) fn attributes(out: &mut String, list: &[Attribute]) {
    out.push('[');
    for (place, attribute) in list.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        out.push_str(r#"{"key":"#);
        quote_into(out, attribute.key());
        out.push_str(r#","value":"#);
        value(out, attribute.value());
        out.push('}');
    }
    out.push(']');
}

/// `value`, written onto the end of `out` as OTLP's `AnyValue`.
pub(crate) fn value(out: &mut String, value: &Value) {
    match value {
        Value::Text(text) => {
            out.push_str(r#"{"stringValue":"#);
            quote_into(out, text);
            out.push('}');
        }
        Value::Bool(value) => {
            let _ = write!(out, r#"{{"boolValue":{value}}}"#);
        }
        Value::Int(value) => {
            let _ = write!(out, r#"{{"intValue":"{value}"}}"#);
        }
        Value::Double(value) => {
            out.push_str(r#"{"doubleValue":"#);
            double(out, *value);
            out.push('}');
        }
        Value::List(list) => {
            let values = list.values();
            out.push_str(r#"{"arrayValue":{"#);
            for (place, each) in values.iter().enumerate() {
                out.push_str(if place == 0 { r#""values":["# } else { "," });
                self::value(out, each);
            }
            out.push_str(if values.is_empty() { "}}" } else { "]}}" });
        }
    }
}

/// The double `value`, written onto the end of `out`: its digits, or the
/// name proto3's JSON gives one that is no number, in a string.
pub(crate) fn double(out: &mut String, value: f64) {
    match lunarlight_json::number(value) {
        Some(digits) => out.push_str(&digits),
        None => {
            let _ = write!(out, r#""{}""#, unfinite(value));
        }
    }
}

#[cfg(test)]
mod tests;

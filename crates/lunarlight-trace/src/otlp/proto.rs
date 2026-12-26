//! What a service says of its work written as an OTLP export in binary
//! protobuf, as OTLP over HTTP and over gRPC carry it, by an encoder of its
//! own: the few messages OTLP sends need a writer of varints, of fixed
//! widths and of lengths, and no generated code.
//!
//! Every field number is the one `opentelemetry-proto` gives it at the
//! version [`PROTO_VERSION`] names, each written beside the message and the
//! field it is in. A field is written in the order of its number, as
//! protobuf's own encoders write one, and a field that holds its default
//! is left out, as proto3 has it, but for a field of a `oneof` or one
//! marked `optional`, whose presence is what it says.

use crate::attribute::{Attribute, Value};
use crate::log::LogRecord;
use crate::metric::{Data, HistogramPoint, Metric, Number, NumberPoint};
use crate::otlp::json::span_flags;
use crate::otlp::{Resource, Scope};
use crate::span::{SpanRecord, Status};

/// The release of `opentelemetry-proto` whose field numbers this writes.
pub const PROTO_VERSION: &str = "1.12.0";

/// The media type of OTLP over HTTP in binary protobuf.
pub const PROTOBUF: &str = "application/x-protobuf";

/// The field numbers of every message written, by the message's name in
/// `opentelemetry-proto` and the field's: what [`PROTO_VERSION`] gives them.
pub mod field {
    /// `ExportTraceServiceRequest.resource_spans`,
    /// `ExportMetricsServiceRequest.resource_metrics` and
    /// `ExportLogsServiceRequest.resource_logs`.
    pub const REQUEST_RESOURCES: u32 = 1;
    /// `ResourceSpans.resource`, `ResourceMetrics.resource` and
    /// `ResourceLogs.resource`.
    pub const RESOURCE: u32 = 1;
    /// `ResourceSpans.scope_spans`, `ResourceMetrics.scope_metrics` and
    /// `ResourceLogs.scope_logs`.
    pub const SCOPES: u32 = 2;
    /// `ScopeSpans.scope`, `ScopeMetrics.scope` and `ScopeLogs.scope`.
    pub const SCOPE: u32 = 1;
    /// `ScopeSpans.spans`, `ScopeMetrics.metrics` and
    /// `ScopeLogs.log_records`.
    pub const RECORDS: u32 = 2;
    /// `Resource.attributes`.
    pub const RESOURCE_ATTRIBUTES: u32 = 1;
    /// `InstrumentationScope.name`.
    pub const SCOPE_NAME: u32 = 1;
    /// `InstrumentationScope.version`.
    pub const SCOPE_VERSION: u32 = 2;
    /// `KeyValue.key`.
    pub const KEY: u32 = 1;
    /// `KeyValue.value`.
    pub const VALUE: u32 = 2;
    /// `AnyValue.string_value`.
    pub const STRING_VALUE: u32 = 1;
    /// `AnyValue.bool_value`.
    pub const BOOL_VALUE: u32 = 2;
    /// `AnyValue.int_value`.
    pub const INT_VALUE: u32 = 3;
    /// `AnyValue.double_value`.
    pub const DOUBLE_VALUE: u32 = 4;
    /// `AnyValue.array_value`.
    pub const ARRAY_VALUE: u32 = 5;
    /// `ArrayValue.values`.
    pub const ARRAY_VALUES: u32 = 1;
    /// `Span.trace_id`.
    pub const SPAN_TRACE_ID: u32 = 1;
    /// `Span.span_id`.
    pub const SPAN_SPAN_ID: u32 = 2;
    /// `Span.trace_state`.
    pub const SPAN_TRACE_STATE: u32 = 3;
    /// `Span.parent_span_id`.
    pub const SPAN_PARENT_SPAN_ID: u32 = 4;
    /// `Span.name`.
    pub const SPAN_NAME: u32 = 5;
    /// `Span.kind`.
    pub const SPAN_KIND: u32 = 6;
    /// `Span.start_time_unix_nano`.
    pub const SPAN_START: u32 = 7;
    /// `Span.end_time_unix_nano`.
    pub const SPAN_END: u32 = 8;
    /// `Span.attributes`.
    pub const SPAN_ATTRIBUTES: u32 = 9;
    /// `Span.dropped_attributes_count`.
    pub const SPAN_DROPPED: u32 = 10;
    /// `Span.status`.
    pub const SPAN_STATUS: u32 = 15;
    /// `Span.flags`.
    pub const SPAN_FLAGS: u32 = 16;
    /// `Status.message`.
    pub const STATUS_MESSAGE: u32 = 2;
    /// `Status.code`.
    pub const STATUS_CODE: u32 = 3;
    /// `Metric.name`.
    pub const METRIC_NAME: u32 = 1;
    /// `Metric.description`.
    pub const METRIC_DESCRIPTION: u32 = 2;
    /// `Metric.unit`.
    pub const METRIC_UNIT: u32 = 3;
    /// `Metric.sum`.
    pub const METRIC_SUM: u32 = 7;
    /// `Metric.histogram`.
    pub const METRIC_HISTOGRAM: u32 = 9;
    /// `Sum.data_points` and `Histogram.data_points`.
    pub const DATA_POINTS: u32 = 1;
    /// `Sum.aggregation_temporality` and
    /// `Histogram.aggregation_temporality`.
    pub const TEMPORALITY: u32 = 2;
    /// `Sum.is_monotonic`.
    pub const MONOTONIC: u32 = 3;
    /// `NumberDataPoint.start_time_unix_nano` and
    /// `HistogramDataPoint.start_time_unix_nano`.
    pub const POINT_START: u32 = 2;
    /// `NumberDataPoint.time_unix_nano` and
    /// `HistogramDataPoint.time_unix_nano`.
    pub const POINT_TIME: u32 = 3;
    /// `NumberDataPoint.as_double`.
    pub const AS_DOUBLE: u32 = 4;
    /// `NumberDataPoint.as_int`.
    pub const AS_INT: u32 = 6;
    /// `NumberDataPoint.attributes`.
    pub const NUMBER_ATTRIBUTES: u32 = 7;
    /// `HistogramDataPoint.count`.
    pub const HISTOGRAM_COUNT: u32 = 4;
    /// `HistogramDataPoint.sum`.
    pub const HISTOGRAM_SUM: u32 = 5;
    /// `HistogramDataPoint.bucket_counts`.
    pub const HISTOGRAM_BUCKETS: u32 = 6;
    /// `HistogramDataPoint.explicit_bounds`.
    pub const HISTOGRAM_BOUNDS: u32 = 7;
    /// `HistogramDataPoint.attributes`.
    pub const HISTOGRAM_ATTRIBUTES: u32 = 9;
    /// `HistogramDataPoint.min`.
    pub const HISTOGRAM_SMALLEST: u32 = 11;
    /// `HistogramDataPoint.max`.
    pub const HISTOGRAM_LARGEST: u32 = 12;
    /// `LogRecord.time_unix_nano`.
    pub const LOG_TIME: u32 = 1;
    /// `LogRecord.severity_number`.
    pub const LOG_SEVERITY_NUMBER: u32 = 2;
    /// `LogRecord.severity_text`.
    pub const LOG_SEVERITY_TEXT: u32 = 3;
    /// `LogRecord.body`.
    pub const LOG_BODY: u32 = 5;
    /// `LogRecord.attributes`.
    pub const LOG_ATTRIBUTES: u32 = 6;
    /// `LogRecord.dropped_attributes_count`.
    pub const LOG_DROPPED: u32 = 7;
    /// `LogRecord.flags`.
    pub const LOG_FLAGS: u32 = 8;
    /// `LogRecord.trace_id`.
    pub const LOG_TRACE_ID: u32 = 9;
    /// `LogRecord.span_id`.
    pub const LOG_SPAN_ID: u32 = 10;
    /// `LogRecord.observed_time_unix_nano`.
    pub const LOG_OBSERVED: u32 = 11;
    /// `Export…ServiceResponse.partial_success`.
    pub const PARTIAL_SUCCESS: u32 = 1;
    /// `Export…PartialSuccess.rejected_spans`, `rejected_data_points` and
    /// `rejected_log_records`.
    pub const REJECTED: u32 = 1;
}

/// How a field's value is laid out: protobuf's wire types.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Wire {
    Varint = 0,
    Fixed64 = 1,
    Length = 2,
    Fixed32 = 5,
}

/// A message being written.
#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn varint(&mut self, mut value: u64) {
        while value >= 0x80 {
            // The low seven bits, with the bit that says more follow, which
            // they never hold, added.
            self.0
                .push(0x80_u8.wrapping_add(u8::try_from(value & 0x7f).unwrap_or_default()));
            value >>= 7;
        }
        self.0.push(u8::try_from(value).unwrap_or_default());
    }

    fn tag(&mut self, field: u32, wire: Wire) {
        // The wire type fills the three bits the shift leaves empty.
        self.varint((u64::from(field) << 3).wrapping_add(u64::from(wire as u8)));
    }

    /// A varint field, left out where it is zero.
    fn uint(&mut self, field: u32, value: u64) {
        if value != 0 {
            self.tag(field, Wire::Varint);
            self.varint(value);
        }
    }

    /// A field of eight bytes, little-endian, left out where it is zero.
    fn fixed64(&mut self, field: u32, value: u64) {
        if value != 0 {
            self.tag(field, Wire::Fixed64);
            self.0.extend_from_slice(&value.to_le_bytes());
        }
    }

    /// A field of four bytes, little-endian, left out where it is zero.
    fn fixed32(&mut self, field: u32, value: u32) {
        if value != 0 {
            self.tag(field, Wire::Fixed32);
            self.0.extend_from_slice(&value.to_le_bytes());
        }
    }

    /// A double, written whatever it is: a field whose presence says it.
    fn double(&mut self, field: u32, value: f64) {
        self.tag(field, Wire::Fixed64);
        self.0.extend_from_slice(&value.to_bits().to_le_bytes());
    }

    /// Bytes, written whatever they are: a field whose presence says them.
    fn bytes(&mut self, field: u32, bytes: &[u8]) {
        self.tag(field, Wire::Length);
        self.varint(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
        self.0.extend_from_slice(bytes);
    }

    /// Text, left out where it is empty.
    fn text(&mut self, field: u32, text: &str) {
        if !text.is_empty() {
            self.bytes(field, text.as_bytes());
        }
    }

    /// The message `write` writes, as the field `field`, written whatever
    /// it holds.
    fn message(&mut self, field: u32, write: impl FnOnce(&mut Self)) {
        let mut inner = Self::default();
        write(&mut inner);
        self.bytes(field, &inner.0);
    }

    /// Each of `values` as eight bytes, packed in one field, left out where
    /// there are none.
    fn packed(&mut self, field: u32, values: impl Iterator<Item = [u8; 8]>) {
        let packed: Vec<u8> = values.flatten().collect();
        if !packed.is_empty() {
            self.bytes(field, &packed);
        }
    }
}

/// `spans` of the service `resource` says, written down by `scope`, as one
/// `ExportTraceServiceRequest`.
#[must_use]
pub fn traces(resource: &Resource, scope: &Scope, spans: &[SpanRecord]) -> Vec<u8> {
    export(resource, scope, |out| {
        for span in spans {
            out.message(field::RECORDS, |out| write_span(out, span));
        }
    })
}

/// `metrics` of the service `resource` says, read by `scope`, as one
/// `ExportMetricsServiceRequest`.
#[must_use]
pub fn metrics(resource: &Resource, scope: &Scope, metrics: &[Metric]) -> Vec<u8> {
    export(resource, scope, |out| {
        for metric in metrics {
            out.message(field::RECORDS, |out| write_metric(out, metric));
        }
    })
}

/// `records` of the service `resource` says, written by `scope`, as one
/// `ExportLogsServiceRequest`.
#[must_use]
pub fn logs(resource: &Resource, scope: &Scope, records: &[LogRecord]) -> Vec<u8> {
    export(resource, scope, |out| {
        for record in records {
            out.message(field::RECORDS, |out| write_log(out, record));
        }
    })
}

/// One resource and one scope, and what `records` writes in it: the three
/// requests are alike in all but what their scope holds.
fn export(resource: &Resource, scope: &Scope, records: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut out = Writer::default();
    out.message(field::REQUEST_RESOURCES, |out| {
        out.message(field::RESOURCE, |out| {
            attributes(out, field::RESOURCE_ATTRIBUTES, resource.attributes());
        });
        out.message(field::SCOPES, |out| {
            out.message(field::SCOPE, |out| {
                out.text(field::SCOPE_NAME, scope.name());
                out.text(
                    field::SCOPE_VERSION,
                    scope.version_said().unwrap_or_default(),
                );
            });
            records(out);
        });
    });
    out.0
}

fn write_span(out: &mut Writer, span: &SpanRecord) {
    let context = span.context();
    out.bytes(field::SPAN_TRACE_ID, &context.trace_id().to_bytes());
    out.bytes(field::SPAN_SPAN_ID, &context.span_id().to_bytes());
    out.text(field::SPAN_TRACE_STATE, &context.state().to_string());
    if let Some(parent) = span.parent() {
        out.bytes(field::SPAN_PARENT_SPAN_ID, &parent.to_bytes());
    }
    out.text(field::SPAN_NAME, span.name());
    out.uint(field::SPAN_KIND, u64::from(span.kind().number()));
    out.fixed64(field::SPAN_START, span.start());
    out.fixed64(field::SPAN_END, span.end());
    attributes(out, field::SPAN_ATTRIBUTES, span.attributes());
    out.uint(field::SPAN_DROPPED, u64::from(span.dropped()));
    if span.status() != &Status::Unset {
        out.message(field::SPAN_STATUS, |out| {
            if let Status::Error(words) = span.status() {
                out.text(field::STATUS_MESSAGE, words);
            }
            out.uint(field::STATUS_CODE, u64::from(span.status().number()));
        });
    }
    out.fixed32(field::SPAN_FLAGS, span_flags(span));
}

fn write_metric(out: &mut Writer, metric: &Metric) {
    out.text(field::METRIC_NAME, metric.name());
    out.text(field::METRIC_DESCRIPTION, metric.description());
    out.text(field::METRIC_UNIT, metric.unit());
    match metric.data() {
        Data::Sum {
            temporality,
            monotonic,
            points,
        } => out.message(field::METRIC_SUM, |out| {
            for point in points {
                out.message(field::DATA_POINTS, |out| write_number(out, point));
            }
            out.uint(field::TEMPORALITY, u64::from(temporality.number()));
            out.uint(field::MONOTONIC, u64::from(*monotonic));
        }),
        Data::Histogram {
            temporality,
            points,
        } => out.message(field::METRIC_HISTOGRAM, |out| {
            for point in points {
                out.message(field::DATA_POINTS, |out| write_histogram(out, point));
            }
            out.uint(field::TEMPORALITY, u64::from(temporality.number()));
        }),
    }
}

fn write_number(out: &mut Writer, point: &NumberPoint) {
    out.fixed64(field::POINT_START, point.start());
    out.fixed64(field::POINT_TIME, point.time());
    match point.value() {
        Number::Double(value) => out.double(field::AS_DOUBLE, value),
        Number::Int(value) => {
            // An `sfixed64`, written whatever it is, as a field of a `oneof`.
            out.tag(field::AS_INT, Wire::Fixed64);
            out.0.extend_from_slice(&value.to_le_bytes());
        }
    }
    attributes(out, field::NUMBER_ATTRIBUTES, point.attributes());
}

fn write_histogram(out: &mut Writer, point: &HistogramPoint) {
    let counted = point.counted();
    out.fixed64(field::POINT_START, point.start());
    out.fixed64(field::POINT_TIME, point.time());
    out.fixed64(field::HISTOGRAM_COUNT, counted.count);
    out.double(field::HISTOGRAM_SUM, counted.sum);
    out.packed(
        field::HISTOGRAM_BUCKETS,
        counted.buckets.iter().map(|count| count.to_le_bytes()),
    );
    out.packed(
        field::HISTOGRAM_BOUNDS,
        point
            .bounds()
            .iter()
            .map(|bound| bound.to_bits().to_le_bytes()),
    );
    attributes(out, field::HISTOGRAM_ATTRIBUTES, point.attributes());
    if let Some(min) = counted.min {
        out.double(field::HISTOGRAM_SMALLEST, min);
    }
    if let Some(max) = counted.max {
        out.double(field::HISTOGRAM_LARGEST, max);
    }
}

fn write_log(out: &mut Writer, record: &LogRecord) {
    out.fixed64(field::LOG_TIME, record.time());
    out.uint(
        field::LOG_SEVERITY_NUMBER,
        u64::from(record.severity().number()),
    );
    out.text(field::LOG_SEVERITY_TEXT, record.severity().text());
    out.message(field::LOG_BODY, |out| {
        value(out, &Value::Text(record.body().to_owned()));
    });
    attributes(out, field::LOG_ATTRIBUTES, record.attributes());
    out.uint(field::LOG_DROPPED, u64::from(record.dropped()));
    out.fixed32(field::LOG_FLAGS, u32::from(record.flags()));
    if let Some(trace) = record.trace_id() {
        out.bytes(field::LOG_TRACE_ID, &trace.to_bytes());
    }
    if let Some(span) = record.span_id() {
        out.bytes(field::LOG_SPAN_ID, &span.to_bytes());
    }
    out.fixed64(field::LOG_OBSERVED, record.time());
}

/// Each of `list` as a `KeyValue` in the field `field`.
fn attributes(out: &mut Writer, field: u32, list: &[Attribute]) {
    for attribute in list {
        out.message(field, |out| {
            out.text(field::KEY, attribute.key());
            out.message(field::VALUE, |out| value(out, attribute.value()));
        });
    }
}

/// `value` as the one field of an `AnyValue` it sets, written whatever it
/// holds, as a field of a `oneof`.
fn value(out: &mut Writer, value: &Value) {
    match value {
        Value::Text(text) => out.bytes(field::STRING_VALUE, text.as_bytes()),
        Value::Bool(value) => {
            out.tag(field::BOOL_VALUE, Wire::Varint);
            out.varint(u64::from(*value));
        }
        Value::Int(value) => {
            out.tag(field::INT_VALUE, Wire::Varint);
            // An `int64` is written as the varint of its two's complement.
            out.varint(u64::from_le_bytes(value.to_le_bytes()));
        }
        Value::Double(value) => out.double(field::DOUBLE_VALUE, *value),
        Value::List(list) => out.message(field::ARRAY_VALUE, |out| {
            for each in list.values() {
                out.message(field::ARRAY_VALUES, |out| self::value(out, &each));
            }
        }),
    }
}

/// How many records a collector's answer in protobuf says it did not take:
/// its `partial_success`'s count of those rejected; none where it says
/// nothing that can be read.
pub(crate) fn rejected(answer: &[u8]) -> u64 {
    let Some(partial) = fields(answer).find_map(|(number, read)| match read {
        Read::Length(bytes) if number == field::PARTIAL_SUCCESS => Some(bytes),
        _ => None,
    }) else {
        return 0;
    };
    fields(partial)
        .find_map(|(number, read)| match read {
            Read::Varint(count) if number == field::REJECTED => Some(count),
            _ => None,
        })
        .unwrap_or_default()
}

/// A field read: what its wire type lays out.
enum Read<'b> {
    Varint(u64),
    Length(&'b [u8]),
    Other,
}

/// Each field of the message `bytes`, by its number, until the first that
/// cannot be read.
fn fields(mut bytes: &[u8]) -> impl Iterator<Item = (u32, Read<'_>)> {
    std::iter::from_fn(move || {
        let tag = read_varint(&mut bytes)?;
        let number = u32::try_from(tag >> 3).ok()?;
        let read = match tag & 7 {
            0 => Read::Varint(read_varint(&mut bytes)?),
            1 => {
                bytes = bytes.get(8..)?;
                Read::Other
            }
            2 => {
                let length = usize::try_from(read_varint(&mut bytes)?).ok()?;
                let (inner, rest) = bytes.split_at_checked(length)?;
                bytes = rest;
                Read::Length(inner)
            }
            5 => {
                bytes = bytes.get(4..)?;
                Read::Other
            }
            _ => return None,
        };
        Some((number, read))
    })
}

/// The varint at the start of `bytes`, which it is taken from; none where
/// it runs past them or past ten bytes.
fn read_varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0_u64;
    for (place, byte) in bytes.iter().enumerate().take(10) {
        let shift = u32::try_from(place).ok()?.checked_mul(7)?;
        value |= u64::from(byte & 0x7f).checked_shl(shift)?;
        if byte & 0x80 == 0 {
            *bytes = bytes.get(place.checked_add(1)?..)?;
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests;

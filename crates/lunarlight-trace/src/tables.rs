//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the headers of Trace
//! Context, the limits a service is held to where it sets none, the words
//! and numbers OTLP writes, the field numbers of its protobuf, and the
//! paths and statuses of its gRPC services.

use lunarlight_http::trace_context::{MOST_MEMBERS, TRACEPARENT, TRACESTATE};
use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value as Json, json};

use crate::otlp::proto::field;
use crate::queue::{ATTRIBUTE_BYTES, ITEM_BYTES, RECORD_BYTES};
use crate::{
    DEFAULT_BOUNDS, Encoding, Kind, Limits, MOST_ANSWER, OVERFLOW, PROTO_VERSION, SECONDS_BOUNDS,
    Severity, Signal, Status, Temporality, grpc, otlp, prometheus,
};

/// Each of `named`, by its name.
fn by_name<T: Copy>(
    each: &[T],
    name: impl Fn(T) -> &'static str,
    value: impl Fn(T) -> Json,
) -> Json {
    let named: Map<String, Json> = each
        .iter()
        .map(|item| (name(*item).to_owned(), value(*item)))
        .collect();
    Json::Object(named)
}

/// The number of each field of OTLP's protobuf that is written, by the name
/// [`field`] gives it.
fn fields() -> Json {
    let fields: Map<String, Json> = [
        ("REQUEST_RESOURCES", field::REQUEST_RESOURCES),
        ("RESOURCE", field::RESOURCE),
        ("SCOPES", field::SCOPES),
        ("SCOPE", field::SCOPE),
        ("RECORDS", field::RECORDS),
        ("RESOURCE_ATTRIBUTES", field::RESOURCE_ATTRIBUTES),
        ("SCOPE_NAME", field::SCOPE_NAME),
        ("SCOPE_VERSION", field::SCOPE_VERSION),
        ("KEY", field::KEY),
        ("VALUE", field::VALUE),
        ("STRING_VALUE", field::STRING_VALUE),
        ("BOOL_VALUE", field::BOOL_VALUE),
        ("INT_VALUE", field::INT_VALUE),
        ("DOUBLE_VALUE", field::DOUBLE_VALUE),
        ("ARRAY_VALUE", field::ARRAY_VALUE),
        ("ARRAY_VALUES", field::ARRAY_VALUES),
        ("SPAN_TRACE_ID", field::SPAN_TRACE_ID),
        ("SPAN_SPAN_ID", field::SPAN_SPAN_ID),
        ("SPAN_TRACE_STATE", field::SPAN_TRACE_STATE),
        ("SPAN_PARENT_SPAN_ID", field::SPAN_PARENT_SPAN_ID),
        ("SPAN_NAME", field::SPAN_NAME),
        ("SPAN_KIND", field::SPAN_KIND),
        ("SPAN_START", field::SPAN_START),
        ("SPAN_END", field::SPAN_END),
        ("SPAN_ATTRIBUTES", field::SPAN_ATTRIBUTES),
        ("SPAN_DROPPED", field::SPAN_DROPPED),
        ("SPAN_STATUS", field::SPAN_STATUS),
        ("SPAN_FLAGS", field::SPAN_FLAGS),
        ("STATUS_MESSAGE", field::STATUS_MESSAGE),
        ("STATUS_CODE", field::STATUS_CODE),
        ("METRIC_NAME", field::METRIC_NAME),
        ("METRIC_DESCRIPTION", field::METRIC_DESCRIPTION),
        ("METRIC_UNIT", field::METRIC_UNIT),
        ("METRIC_SUM", field::METRIC_SUM),
        ("METRIC_HISTOGRAM", field::METRIC_HISTOGRAM),
        ("DATA_POINTS", field::DATA_POINTS),
        ("TEMPORALITY", field::TEMPORALITY),
        ("MONOTONIC", field::MONOTONIC),
        ("POINT_START", field::POINT_START),
        ("POINT_TIME", field::POINT_TIME),
        ("AS_DOUBLE", field::AS_DOUBLE),
        ("AS_INT", field::AS_INT),
        ("NUMBER_ATTRIBUTES", field::NUMBER_ATTRIBUTES),
        ("HISTOGRAM_COUNT", field::HISTOGRAM_COUNT),
        ("HISTOGRAM_SUM", field::HISTOGRAM_SUM),
        ("HISTOGRAM_BUCKETS", field::HISTOGRAM_BUCKETS),
        ("HISTOGRAM_BOUNDS", field::HISTOGRAM_BOUNDS),
        ("HISTOGRAM_ATTRIBUTES", field::HISTOGRAM_ATTRIBUTES),
        ("HISTOGRAM_SMALLEST", field::HISTOGRAM_SMALLEST),
        ("HISTOGRAM_LARGEST", field::HISTOGRAM_LARGEST),
        ("LOG_TIME", field::LOG_TIME),
        ("LOG_SEVERITY_NUMBER", field::LOG_SEVERITY_NUMBER),
        ("LOG_SEVERITY_TEXT", field::LOG_SEVERITY_TEXT),
        ("LOG_BODY", field::LOG_BODY),
        ("LOG_ATTRIBUTES", field::LOG_ATTRIBUTES),
        ("LOG_DROPPED", field::LOG_DROPPED),
        ("LOG_FLAGS", field::LOG_FLAGS),
        ("LOG_TRACE_ID", field::LOG_TRACE_ID),
        ("LOG_SPAN_ID", field::LOG_SPAN_ID),
        ("LOG_OBSERVED", field::LOG_OBSERVED),
        ("PARTIAL_SUCCESS", field::PARTIAL_SUCCESS),
        ("REJECTED", field::REJECTED),
    ]
    .into_iter()
    .map(|(name, number)| (name.to_owned(), json!(number)))
    .collect();
    Json::Object(fields)
}

#[test]
fn the_tables_are_the_constants() {
    let limits = Limits::new();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "TRACEPARENT": TRACEPARENT,
            "TRACESTATE": TRACESTATE,
            "MOST_MEMBERS": MOST_MEMBERS,
            "MOST_ANSWER": MOST_ANSWER,
            "LIMITS": {
                "records": limits.most_records(),
                "batch": limits.most_batch(),
                "attributes": limits.most_attributes(),
                "value": limits.most_value(),
                "wait_ms": u64::try_from(limits.most_wait().as_millis()).unwrap(),
                "series": limits.most_series(),
                "bytes": limits.most_bytes(),
            },
            "WEIGHTS": {
                "record": RECORD_BYTES,
                "attribute": ATTRIBUTE_BYTES,
                "item": ITEM_BYTES,
            },
            "SERVICE": otlp::SERVICE,
            "SCOPE": otlp::SCOPE,
            "OVERFLOW": OVERFLOW,
            "DEFAULT_BOUNDS": DEFAULT_BOUNDS,
            "SECONDS_BOUNDS": SECONDS_BOUNDS,
            "SIGNALS": by_name(&Signal::ALL, Signal::name, |signal| json!({
                "records": signal.records(),
                "grpc_path": grpc::path(signal),
            })),
            "ENCODINGS": by_name(&Encoding::ALL, Encoding::name, |encoding| json!(encoding.media_type())),
            "KINDS": by_name(&Kind::ALL, Kind::name, |kind| json!(kind.number())),
            "STATUSES": {
                "unset": Status::Unset.number(),
                "ok": Status::Ok.number(),
                "error": Status::Error(String::new()).number(),
            },
            "SEVERITIES": by_name(&Severity::ALL, Severity::name, |severity| json!({
                "number": severity.number(),
                "text": severity.text(),
            })),
            "TEMPORALITIES": by_name(&Temporality::ALL, Temporality::name, |temporality| json!(temporality.number())),
            "PROTO_VERSION": PROTO_VERSION,
            "FIELDS": fields(),
            "GRPC": {
                "status": grpc::STATUS,
                "message": grpc::MESSAGE,
                "ok": grpc::OK,
                "unknown": grpc::UNKNOWN,
                "retryable": grpc::RETRYABLE,
            },
            "PROMETHEUS": prometheus::CONTENT_TYPE,
        }))
        .unwrap();
}

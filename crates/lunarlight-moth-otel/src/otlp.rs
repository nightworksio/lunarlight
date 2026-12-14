//! Spans written as an OTLP export of traces, in JSON as OTLP over HTTP
//! carries it.
//!
//! JSON and not protobuf: it needs no encoder of protobuf's, the kit writes
//! JSON already, and every collector that takes OTLP over HTTP takes it.
//! Ids are written as hexadecimal digits and the enums as their numbers,
//! as OTLP's JSON has them, and a 64-bit integer as its digits in a string,
//! as proto3's JSON writes one. A field that holds its default is left
//! out.

use std::fmt::Write as _;

use lunarlight_json::quote_into;
use serde_json::Number;

use crate::attribute::{Attribute, Value, unfinite};
use crate::span::{Record, Status};

/// The name of the scope every span is written under: the library that
/// made it.
pub(crate) const SCOPE: &str = "lunarlight-moth-otel";

/// The flag of a span's flags that says whether its parent's remoteness is
/// known, which it always is here.
const KNOWS_REMOTE: u32 = 0x100;

/// The flag of a span's flags that says its parent is another service's.
const REMOTE: u32 = 0x200;

/// `spans` of the service `resource` says, written as one export: one
/// resource, one scope, and the spans in their order.
pub(crate) fn encode(resource: &[Attribute], spans: &[Record]) -> String {
    let mut out = String::from(r#"{"resourceSpans":[{"resource":{"attributes":"#);
    attributes(&mut out, resource);
    out.push_str(r#"},"scopeSpans":[{"scope":{"name":"#);
    quote_into(&mut out, SCOPE);
    out.push_str(r#"},"spans":["#);
    for (place, span) in spans.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        write_span(&mut out, span);
    }
    out.push_str("]}]}]}");
    out
}

/// `span`, written onto the end of `out`.
fn write_span(out: &mut String, span: &Record) {
    let context = &span.context;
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
    let mut flags = KNOWS_REMOTE | u32::from(context.is_sampled());
    if let Some((parent, remote)) = span.parent {
        let _ = write!(out, r#","parentSpanId":"{parent}""#);
        if remote {
            flags |= REMOTE;
        }
    }
    let _ = write!(out, r#","flags":{flags},"name":"#);
    quote_into(out, &span.name);
    let _ = write!(
        out,
        r#","kind":{},"startTimeUnixNano":"{}","endTimeUnixNano":"{}""#,
        span.kind.number(),
        span.start,
        span.end
    );
    if !span.attributes.is_empty() {
        out.push_str(r#","attributes":"#);
        attributes(out, &span.attributes);
    }
    if span.dropped > 0 {
        let _ = write!(out, r#","droppedAttributesCount":{}"#, span.dropped);
    }
    match &span.status {
        Status::Unset => {}
        Status::Error(words) if !words.is_empty() => {
            out.push_str(r#","status":{"message":"#);
            quote_into(out, words);
            let _ = write!(out, r#","code":{}}}"#, span.status.number());
        }
        status => {
            let _ = write!(out, r#","status":{{"code":{}}}"#, status.number());
        }
    }
    out.push('}');
}

/// `list`, written onto the end of `out` as OTLP's list of key and value.
fn attributes(out: &mut String, list: &[Attribute]) {
    out.push('[');
    for (place, attribute) in list.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        out.push_str(r#"{"key":"#);
        quote_into(out, &attribute.key);
        out.push_str(r#","value":"#);
        value(out, &attribute.value);
        out.push('}');
    }
    out.push(']');
}

/// `value`, written onto the end of `out` as OTLP's `AnyValue`.
fn value(out: &mut String, value: &Value) {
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
        Value::Double(value) => match Number::from_f64(*value) {
            Some(number) => {
                let _ = write!(out, r#"{{"doubleValue":{number}}}"#);
            }
            None => {
                let _ = write!(out, r#"{{"doubleValue":"{}"}}"#, unfinite(*value));
            }
        },
    }
}

#[cfg(test)]
mod tests;

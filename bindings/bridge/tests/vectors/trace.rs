//! `vectors/trace/`, through the surface's `trace` module, each text
//! through a redactor of the rules that ship.

#![cfg(feature = "trace")]

use std::time::Duration;

use crate::surface::Instant;
use crate::surface::redact::Redactor;
use crate::surface::secret::Secret;
use crate::surface::trace::{
    Endpoint, Export, Logger, Meter, Tracer, received, traceparent, tracestate,
};
use lunarlight_testkit::vectors::{Vector, answer_vectors, hex, unhex};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/trace");

/// The collector every export of a vector is sent to.
const COLLECTOR: &[u8] = b"https://collector.example/v1/";

/// What the bridge answered, as the vector expects it.
fn answered(answer: Result<String, lunarlight_bridge::Failure>) -> Value {
    match answer {
        Ok(text) => json!({ "ok": serde_json::from_str::<Value>(&text).unwrap() }),
        Err(failure) => json!({ "error": failure.kind }),
    }
}

/// The nanoseconds since the Unix epoch `text` writes the digits of.
fn nanos(text: &Value) -> u64 {
    text.as_str().unwrap().parse().unwrap()
}

/// The instant `text` writes in nanoseconds: every one of the vectors is a
/// whole millisecond.
fn at(text: &Value) -> Instant {
    Instant::of(i64::try_from(nanos(text) / 1_000_000).unwrap()).unwrap()
}

/// The endpoint of the encoding a case's directory names.
fn endpoint(case: &str) -> Endpoint {
    let encoding = if case.contains("/protobuf/") {
        "protobuf"
    } else {
        "json"
    };
    let url = Secret::new(COLLECTOR, None);
    let given = json!({ "encoding": encoding, "url": [{ "secret": 0 }] });
    Endpoint::new(&given.to_string(), &[&url]).unwrap()
}

/// What `sent` carries, as a vector writes it.
fn written(case: &str, sent: Option<Export>) -> Value {
    sent.map_or(Value::Null, |sent| {
        if case.contains("/protobuf/") {
            json!(hex(sent.body()))
        } else {
            serde_json::from_slice(sent.body()).unwrap()
        }
    })
}

/// A context as the vectors write one.
fn context(context: &Value) -> Value {
    json!({
        "trace_id": context["trace_id"],
        "parent_id": context["span_id"],
        "sampled": context["sampled"],
        "tracestate": context["members"],
    })
}

/// The context a case says a span or a record was received in.
fn handed(told: &Value) -> Value {
    json!({
        "traceparent": told["traceparent"],
        "tracestate": told.get("tracestate").cloned().unwrap_or_else(|| json!("")),
    })
}

/// The attributes of a case, as the bridge reads them: the same shape.
fn attributes(told: &Value) -> String {
    told.get("attributes")
        .cloned()
        .unwrap_or_else(|| json!([]))
        .to_string()
}

fn traces(case: &str, input: &Value) -> Value {
    let redactor = Redactor::new("{}", &[]).unwrap();
    let mut described = json!({ "service": input["service"], "resource": input.get("resource").cloned().unwrap_or_else(|| json!([])) });
    if let Some(bytes) = input.get("bytes") {
        described["limits"] = json!({ "bytes": bytes });
    }
    let tracer = Tracer::new(&described.to_string(), &endpoint(case), &redactor).unwrap();
    let mut begun: Vec<Value> = Vec::new();
    for span in input["spans"].as_array().unwrap() {
        let mut random = Vec::new();
        let parent = match span.get("parent") {
            None => {
                random.extend(unhex(span["trace_id"].as_str().unwrap()).unwrap());
                Value::Null
            }
            Some(parent) => match parent.get("span") {
                Some(at) => begun[usize::try_from(at.as_u64().unwrap()).unwrap()].clone(),
                None => handed(parent),
            },
        };
        random.extend(unhex(span["span_id"].as_str().unwrap()).unwrap());
        let request = json!({ "name": span["name"], "kind": span["kind"], "parent": parent });
        let made = tracer
            .begin(&request.to_string(), &random, at(&span["start"]))
            .unwrap()
            .unwrap();
        made.set(&attributes(span)).unwrap();
        if let Some(status) = span.get("status") {
            made.status(&status.to_string()).unwrap();
        }
        begun.push(serde_json::from_str(&made.context()).unwrap());
        made.end(Duration::from_nanos(
            nanos(&span["end"]) - nanos(&span["start"]),
        ));
    }
    json!({ "ok": written(case, tracer.take()) })
}

fn metrics(case: &str, input: &Value) -> Value {
    let redactor = Redactor::new("{}", &[]).unwrap();
    let mut described = json!({ "service": input["service"], "temporality": input["temporality"] });
    if let Some(series) = input.get("series") {
        described["limits"] = json!({ "series": series });
    }
    let meter = Meter::new(&described.to_string(), &redactor, at(&input["start"])).unwrap();
    let instruments = input["instruments"].as_array().unwrap();
    for instrument in instruments {
        let text = |name: &str| instrument.get(name).and_then(Value::as_str).unwrap_or("");
        if instrument["kind"] == "counter" {
            drop(meter.counter(text("name"), text("description"), text("unit")));
        } else {
            let bounds = instrument.get("bounds").cloned().unwrap_or(Value::Null);
            let histogram = meter.histogram(
                text("name"),
                text("description"),
                text("unit"),
                &bounds.to_string(),
            );
            drop(histogram.unwrap());
        }
    }
    let endpoint = endpoint(case);
    let mut read = Vec::new();
    for step in input["steps"].as_array().unwrap() {
        for recorded in step["record"].as_array().unwrap() {
            let name = recorded["instrument"].as_str().unwrap();
            let kind = instruments
                .iter()
                .find(|instrument| instrument["name"] == name)
                .map(|instrument| &instrument["kind"])
                .unwrap();
            let value = &recorded["value"];
            if kind == "counter" {
                let counter = meter.counter(name, "", "");
                let whole = format!("{}", value.as_f64().unwrap()).parse().unwrap();
                counter.add(whole, &attributes(recorded)).unwrap();
            } else {
                let histogram = meter.histogram(name, "", "", "[]").unwrap();
                histogram
                    .record(value.as_f64().unwrap(), &attributes(recorded))
                    .unwrap();
            }
        }
        let now = at(&step["time"]);
        if case.contains("/prometheus/") {
            read.push(json!(meter.prometheus(now)));
        } else {
            read.push(written(case, meter.take(&endpoint, now)));
        }
    }
    json!({ "ok": read })
}

fn logs(case: &str, input: &Value) -> Value {
    let redactor = Redactor::new("{}", &[]).unwrap();
    let described = json!({ "service": input["service"] });
    let logger = Logger::new(&described.to_string(), &endpoint(case), &redactor).unwrap();
    for record in input["records"].as_array().unwrap() {
        let emitted = json!({
            "severity": record["severity"],
            "body": record["body"],
            "attributes": record.get("attributes").cloned().unwrap_or_else(|| json!([])),
            "context": record.get("context").map(handed),
        });
        logger
            .emit(&emitted.to_string(), at(&record["time"]))
            .unwrap();
    }
    json!({ "ok": written(case, logger.take()) })
}

/// How many of the records of an `answers/` case, taken in one export, the
/// collector took of those it answered its `body` of, in JSON.
fn answers(input: &Value) -> Value {
    let redactor = Redactor::new("{}", &[]).unwrap();
    let described = json!({ "service": "answered" }).to_string();
    let endpoint = endpoint("answers/json/");
    let records = usize::try_from(input["records"].as_u64().unwrap()).unwrap();
    let answer = json!({ "status": 200, "headers": [["content-type", "application/json"]] });
    let answer = answer.to_string();
    let body = input["body"].as_str().unwrap().as_bytes();
    let sent = |export: Option<Export>| export.unwrap().records();
    let epoch = Instant::of(0).unwrap();
    let taken = match input["signal"].as_str().unwrap() {
        "traces" => {
            let tracer = Tracer::new(&described, &endpoint, &redactor).unwrap();
            let begun = json!({ "name": "sent", "kind": "internal", "parent": null }).to_string();
            for _ in 0..records {
                let span = tracer.begin(&begun, &[1; 24], epoch).unwrap().unwrap();
                span.end(Duration::ZERO);
            }
            tracer.settle(sent(tracer.take()), &answer, body)
        }
        "metrics" => {
            let described = json!({ "service": "answered", "temporality": "cumulative" });
            let meter = Meter::new(&described.to_string(), &redactor, epoch).unwrap();
            let counter = meter.counter("sent", "", "");
            for record in 0..records {
                let told = json!([{ "key": "record", "int": record }]);
                counter.add(1, &told.to_string()).unwrap();
            }
            meter.settle(sent(meter.take(&endpoint, epoch)), &answer, body)
        }
        "logs" => {
            let logger = Logger::new(&described, &endpoint, &redactor).unwrap();
            let emitted = json!({ "severity": "info", "body": "sent" }).to_string();
            for _ in 0..records {
                logger.emit(&emitted, epoch).unwrap();
            }
            logger.settle(sent(logger.take()), &answer, body)
        }
        other => panic!("no signal {other}"),
    };
    json!({ "ok": taken.unwrap() })
}

/// The secret `value`, under the name and bound to the hosts `bound` says, or
/// under none and to nothing where it is `null`.
fn held(value: &str, bound: &Value) -> Secret {
    if bound.is_null() {
        return Secret::new(value.as_bytes(), None);
    }
    let secret = Secret::new(value.as_bytes(), bound["name"].as_str());
    let hosts = bound["hosts"].to_string();
    secret
        .bound_to_listed(&hosts, bound["plain"] == true)
        .unwrap()
}

/// The host of a collector, or that a secret of it is bound elsewhere.
fn collector(input: &Value) -> Value {
    let url = held(input["url"].as_str().unwrap(), &input["url_bound"]);
    let key = held("Bearer tok-4f9a", &input["key_bound"]);
    let mut given = json!({
        "encoding": input["encoding"],
        "url": [{ "secret": 0 }],
        "headers": [["authorization", 1]],
    });
    if let Some(signal) = input["signal"].as_str() {
        given["signal"] = json!(signal);
    }
    match Endpoint::new(&given.to_string(), &[&url, &key]) {
        Ok(made) => json!({ "ok": { "host": made.host() } }),
        Err(failure) => json!({ "error": failure.kind }),
    }
}

/// The answer the bridge gives the vector of `case`, in the shape of its
/// `expect`.
fn answer(case: &str, input: &Value) -> Value {
    match case.split_once('/').map(|(kind, _)| kind) {
        Some("traceparent") => answered(traceparent(input["traceparent"].as_str().unwrap())),
        Some("tracestate") => answered(tracestate(&input["tracestate"].to_string())),
        Some("context") => {
            let read = received(&input["headers"].to_string()).unwrap();
            let read: Value = serde_json::from_str(&read).unwrap();
            json!({ "ok": if read.is_null() { read } else { context(&read) } })
        }
        Some("traces") => traces(case, input),
        Some("metrics") => metrics(case, input),
        Some("logs") => logs(case, input),
        Some("answers") => answers(input),
        Some("endpoint") => collector(input),
        _ => panic!("{case} is no kind of case trace answers"),
    }
}

#[test]
fn every_trace_vector_is_answered_through_the_bridge() {
    let ran = answer_vectors(VECTORS, "trace", |vector: Vector| {
        let answer = answer(&vector.case, &vector.input);
        (vector.expect, answer)
    })
    .unwrap();
    assert_eq!(ran, 144, "vectors/trace holds 144 vectors");
}

//! `trace`: what the vectors do not ask of a context, a tracer, a meter
//! and a logger, answered as the bridge answers it; and a collector's
//! address and headers, lent as secret handles, which no answer writes
//! out and an export hands back as handles of their own.

use std::time::Duration;

use lunarlight_bridge::redact::Redactor as Redacting;
use lunarlight_bridge::secret::Secret as Held;
use lunarlight_bridge::trace as bridge;
use lunarlight_c::trace::logger::{lunarlight_trace_logger_due, lunarlight_trace_logger_emit};
use lunarlight_c::trace::meter::{
    lunarlight_trace_meter_new, lunarlight_trace_meter_prometheus, lunarlight_trace_meter_take,
};
use lunarlight_c::trace::{
    LUNARLIGHT_TRACE_MOST_DRAWN, lunarlight_trace_export_secret, lunarlight_trace_tracer_begin,
    lunarlight_trace_tracer_due,
};
use serde_json::{Value, json};

use super::surface::redact::Redactor;
use super::surface::secret::Secret;
use super::surface::trace::{
    Endpoint, Logger, Meter, Tracer, carried, received, traceparent, tracestate,
};
use super::surface::{self, called, checked};
use super::{NOT_UTF8, UNREAD, at, declined, said};

const TOKEN: &str = "hunter2-token";
const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

/// The URL of a collector that lets a service in by the token in its
/// query and by a user and a password, and the header that carries its
/// key.
fn values() -> [String; 2] {
    [
        format!("https://user:pass@collector.example:4318/v1/traces?token={TOKEN}"),
        format!("Bearer {TOKEN}"),
    ]
}

/// An endpoint that writes JSON, its address and its header each secret.
const GIVEN: &str =
    r#"{ "encoding": "json", "url": [{ "secret": 0 }], "headers": [["authorization", 1]] }"#;

fn endpoint() -> Endpoint {
    let [url, key] = values();
    let (url, key) = (
        Secret::new(url.as_bytes(), Some("COLLECTOR")),
        Secret::new(key.as_bytes(), None),
    );
    Endpoint::new(GIVEN, &[&url, &key]).unwrap()
}

fn bridged_endpoint() -> bridge::Endpoint {
    let [url, key] = values();
    let (url, key) = (
        Held::new(url.as_bytes(), None),
        Held::new(key.as_bytes(), None),
    );
    bridge::Endpoint::new(GIVEN, &[&url, &key]).unwrap()
}

/// Twenty-four random bytes, of which a span's ids are drawn.
const RANDOM: [u8; LUNARLIGHT_TRACE_MOST_DRAWN] = [7; LUNARLIGHT_TRACE_MOST_DRAWN];

#[test]
fn a_context_is_read_and_carried_on_as_the_bridge_s() {
    for given in [
        PARENT,
        "x",
        "ff-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01",
    ] {
        assert_eq!(traceparent(given), bridge::traceparent(given), "{given}");
    }
    for values in [r#"["a=1", "b=2"]"#, r#"["A=1"]"#, "{}"] {
        assert_eq!(tracestate(values), bridge::tracestate(values), "{values}");
    }
    let headers = json!([["traceparent", PARENT], ["tracestate", "a=1"]]).to_string();
    for headers in [headers.as_str(), "[]", "{}"] {
        assert_eq!(received(headers), bridge::received(headers), "{headers}");
    }
    let handed = json!({ "traceparent": PARENT, "tracestate": "a=1" }).to_string();
    for context in [handed.as_str(), r#"{ "traceparent": "x" }"#, "[]"] {
        assert_eq!(carried(context), bridge::carried(context), "{context}");
    }
    let unread = called(|out, failure| {
        // SAFETY: the text is lent for the call; it is not UTF-8.
        unsafe {
            lunarlight_c::trace::lunarlight_trace_traceparent(NOT_UTF8.as_ptr(), 2, out, failure)
        }
    });
    assert_eq!(said(&declined(unread)), UNREAD);
}

#[test]
fn an_endpoint_shows_its_host_alone_and_hands_its_secrets_back_as_handles() {
    let endpoint = endpoint();
    assert_eq!(endpoint.host(), "collector.example");
    for given in [
        r#"{ "encoding": "xml", "url": "https://a.example" }"#,
        r#"{ "encoding": "grpc", "url": "https://a.example" }"#,
        r#"{ "encoding": "json", "url": [{ "secret": 3 }] }"#,
        "[]",
    ] {
        assert_eq!(
            Endpoint::new(given, &[]).err(),
            bridge::Endpoint::new(given, &[]).err(),
            "{given}"
        );
    }

    let redactor = Redactor::new("{}", &[]).unwrap();
    let tracer = Tracer::new(r#"{ "service": "notes" }"#, &endpoint, &redactor).unwrap();
    let span = tracer
        .begin(
            r#"{ "name": "GET /notes", "kind": "server", "parent": null }"#,
            &RANDOM,
            at(1),
        )
        .unwrap()
        .unwrap();
    span.end(Duration::from_millis(1));
    let export = tracer.take().unwrap();
    assert_eq!(export.signal(), "traces");
    assert_eq!(export.records(), 1);
    assert_eq!(export.host(), "collector.example");
    let request: Value = serde_json::from_str(&export.request()).unwrap();
    assert_eq!(request["url"], json!([{ "secret": 0 }]));
    assert_eq!(
        request["headers"][1],
        json!(["authorization", [{ "secret": 1 }]])
    );
    for written in [
        export.request(),
        endpoint.host(),
        export.host(),
        tracer.counts(),
    ] {
        assert!(!written.contains(TOKEN), "{written}");
        assert!(!written.contains("pass"), "{written}");
    }
    let exposed: Vec<String> = export
        .secrets()
        .iter()
        .map(|secret| {
            surface::text(
                called(|out, failure| {
                    lunarlight_c::secret::lunarlight_secret_expose(secret.0.lent(), out, failure)
                })
                .unwrap(),
            )
        })
        .collect();
    assert_eq!(exposed, values().to_vec());
    let beyond =
        called(|out, failure| lunarlight_trace_export_secret(export.held.lent(), 2, out, failure));
    assert_eq!(
        said(&declined(beyond)),
        ("request", "the request names no secret at 2")
    );
}

#[test]
fn a_tracer_answers_as_the_bridge_s() {
    let (redactor, redacting) = (
        Redactor::new("{}", &[]).unwrap(),
        Redacting::new("{}", &[]).unwrap(),
    );
    let described = r#"{ "service": "notes", "limits": { "batch": 1 } }"#;
    let tracer = Tracer::new(described, &endpoint(), &redactor).unwrap();
    let bridged = bridge::Tracer::new(described, &bridged_endpoint(), &redacting).unwrap();
    assert_eq!(
        Tracer::new("[]", &endpoint(), &redactor).err(),
        bridge::Tracer::new("[]", &bridged_endpoint(), &redacting).err()
    );

    let begun = json!({
        "name": "GET /notes",
        "kind": "server",
        "parent": { "traceparent": PARENT },
    })
    .to_string();
    assert!(tracer.begin(&begun, &RANDOM[..2], at(1)).unwrap().is_none());
    assert!(
        bridged
            .begin(&begun, &RANDOM[..2], at(1))
            .unwrap()
            .is_none()
    );
    for refused in [
        r#"{ "name": "a", "kind": "sideways", "parent": null }"#,
        "[]",
    ] {
        assert_eq!(
            tracer.begin(refused, &RANDOM, at(1)).err(),
            bridged.begin(refused, &RANDOM, at(1)).err()
        );
    }
    let span = tracer.begin(&begun, &RANDOM, at(1)).unwrap().unwrap();
    let held = bridged.begin(&begun, &RANDOM, at(1)).unwrap().unwrap();
    assert_eq!(span.context(), held.context());
    assert!(span.is_recording());
    span.name("GET /notes/{id}");
    held.name("GET /notes/{id}");
    let attributes = r#"[{ "key": "a", "int": 1 }]"#;
    assert_eq!(span.set(attributes), held.set(attributes));
    assert_eq!(span.set("{}"), held.set("{}"));
    let status = r#"{ "error": "gone" }"#;
    assert_eq!(span.status(status), held.status(status));
    assert_eq!(span.status(r#""maybe""#), held.status(r#""maybe""#));
    span.end(Duration::from_millis(1));
    held.end(Duration::from_millis(1));
    assert!(!span.is_recording());

    let headers = json!([["traceparent", PARENT]]).to_string();
    for headers in [headers.as_str(), "[]", "{}"] {
        assert_eq!(tracer.carried_on(headers), bridged.carried_on(headers));
    }
    assert_eq!(tracer.counts(), bridged.counts());
    assert_eq!(tracer.pending(), bridged.pending());
    assert_eq!(tracer.due(at(2)), bridged.due(at(2)));
    let (export, exported) = (tracer.take().unwrap(), bridged.take().unwrap());
    assert_eq!(export.body(), exported.body());
    for (answer, body) in [
        (r#"{ "status": 200, "headers": [] }"#, &b""[..]),
        (r#"{ "status": 400, "headers": [] }"#, &b"no"[..]),
        (r#"{ "unanswered": "timed_out" }"#, &b""[..]),
        (r#"{ "unanswered": "lost" }"#, &b""[..]),
    ] {
        assert_eq!(
            tracer.settle(1, answer, body),
            bridged.settle(1, answer, body),
            "{answer}"
        );
    }
    assert_eq!(tracer.counts(), bridged.counts());
    assert!(tracer.take().is_none());
}

#[test]
fn a_meter_answers_as_the_bridge_s() {
    let (redactor, redacting) = (
        Redactor::new("{}", &[]).unwrap(),
        Redacting::new("{}", &[]).unwrap(),
    );
    let described = r#"{ "service": "notes", "temporality": "delta" }"#;
    let meter = Meter::new(described, &redactor, at(0)).unwrap();
    let bridged = bridge::Meter::new(described, &redacting, at(0)).unwrap();
    let wrong = r#"{ "service": "notes", "temporality": "sideways" }"#;
    assert_eq!(
        Meter::new(wrong, &redactor, at(0)).err(),
        bridge::Meter::new(wrong, &redacting, at(0)).err()
    );
    let counter = meter.counter("requests", "Requests served.", "1");
    let bridged_counter = bridged.counter("requests", "Requests served.", "1");
    assert_eq!(counter.add(2, "[]"), bridged_counter.add(2, "[]"));
    assert_eq!(counter.add(2, "{}"), bridged_counter.add(2, "{}"));
    assert_eq!(
        meter.histogram("took", "", "ms", "[").err(),
        bridged.histogram("took", "", "ms", "[").err()
    );
    let histogram = meter.histogram("took", "", "ms", "null").unwrap();
    let measured = bridged.histogram("took", "", "ms", "null").unwrap();
    assert_eq!(histogram.record(3.5, "[]"), measured.record(3.5, "[]"));
    assert_eq!(histogram.record(3.5, "{}"), measured.record(3.5, "{}"));
    assert_eq!(meter.prometheus(at(1000)), bridged.prometheus(at(1000)));
    let export = meter.take(&endpoint(), at(2000)).unwrap();
    let exported = bridged.take(&bridged_endpoint(), at(2000)).unwrap();
    assert_eq!(export.body(), exported.body());
    assert_eq!(export.signal(), "metrics");
    let ok = r#"{ "status": 200, "headers": [] }"#;
    assert_eq!(
        meter.settle(export.records(), ok, b""),
        bridged.settle(exported.records(), ok, b"")
    );
    assert_eq!(meter.counts(), bridged.counts());
}

#[test]
fn a_logger_answers_as_the_bridge_s() {
    let (redactor, redacting) = (
        Redactor::new("{}", &[]).unwrap(),
        Redacting::new("{}", &[]).unwrap(),
    );
    let described = r#"{ "service": "notes" }"#;
    let logger = Logger::new(described, &endpoint(), &redactor).unwrap();
    let bridged = bridge::Logger::new(described, &bridged_endpoint(), &redacting).unwrap();
    let emitted = json!({
        "severity": "warn",
        "body": format!("Authorization: Bearer {TOKEN}"),
        "context": { "traceparent": PARENT },
    })
    .to_string();
    for record in [
        emitted.as_str(),
        r#"{ "severity": "loud", "body": "a" }"#,
        r#"{ "severity": "info", "body": "a", "context": { "traceparent": "x" } }"#,
    ] {
        assert_eq!(
            logger.emit(record, at(1)),
            bridged.emit(record, at(1)),
            "{record}"
        );
    }
    assert_eq!(logger.pending(), bridged.pending());
    assert_eq!(logger.due(at(1)), bridged.due(at(1)));
    let (export, exported) = (logger.take().unwrap(), bridged.take().unwrap());
    assert_eq!(export.body(), exported.body());
    assert!(!String::from_utf8_lossy(export.body()).contains(TOKEN));
    let refused = r#"{ "status": 503, "headers": [] }"#;
    assert_eq!(
        logger.settle(1, refused, b""),
        bridged.settle(1, refused, b"")
    );
    assert_eq!(logger.counts(), bridged.counts());
}

#[test]
fn a_time_past_every_instant_is_refused_and_nothing_is_begun_or_taken() {
    const PAST: i64 = 253_402_207_201_000;
    let redactor = Redactor::new("{}", &[]).unwrap();
    let service = r#"{ "service": "notes" }"#;
    let tracer = Tracer::new(service, &endpoint(), &redactor).unwrap();
    let logger = Logger::new(service, &endpoint(), &redactor).unwrap();
    let metered = r#"{ "service": "notes", "temporality": "delta" }"#;
    let meter = Meter::new(metered, &redactor, at(0)).unwrap();
    meter.counter("requests", "", "1").add(1, "[]").unwrap();
    let begun = r#"{ "name": "a", "kind": "client" }"#;
    let emitted = r#"{ "severity": "info", "body": "a" }"#;
    for refused in [
        declined(called(|out, failure| {
            // SAFETY: the span and the random bytes are lent for the call.
            unsafe {
                lunarlight_trace_tracer_begin(
                    tracer.0.lent(),
                    begun.as_ptr(),
                    begun.len(),
                    RANDOM.as_ptr(),
                    RANDOM.len(),
                    PAST,
                    out,
                    failure,
                )
            }
        })),
        declined(called(|out, failure| {
            lunarlight_trace_tracer_due(tracer.0.lent(), PAST, out, failure)
        })),
        declined(called(|out, failure| {
            // SAFETY: the configuration is lent for the call.
            unsafe {
                lunarlight_trace_meter_new(
                    metered.as_ptr(),
                    metered.len(),
                    redactor.0.lent(),
                    PAST,
                    out,
                    failure,
                )
            }
        })),
        declined(called(|out, failure| {
            lunarlight_trace_meter_take(meter.0.lent(), endpoint().0.lent(), PAST, out, failure)
        })),
        declined(called(|out, failure| {
            lunarlight_trace_meter_prometheus(meter.0.lent(), PAST, out, failure)
        })),
        declined(checked(|failure| {
            // SAFETY: the record is lent for the call.
            unsafe {
                lunarlight_trace_logger_emit(
                    logger.0.lent(),
                    emitted.as_ptr(),
                    emitted.len(),
                    PAST,
                    failure,
                )
            }
        })),
        declined(called(|out, failure| {
            lunarlight_trace_logger_due(logger.0.lent(), PAST, out, failure)
        })),
    ] {
        assert_eq!(refused.kind, "request");
    }
    assert_eq!((tracer.pending(), logger.pending()), (0, 0));
    assert!(meter.take(&endpoint(), at(1)).is_some());
}

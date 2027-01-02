use std::fmt;
use std::time::Duration;

use super::*;
use crate::instant::Instant;
use crate::redact::Redactor;
use crate::secret::Secret;

const TOKEN: &str = "hunter2-token";
const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

/// The instant `milliseconds` after the Unix epoch.
fn at(milliseconds: i64) -> Instant {
    Instant::of(milliseconds).unwrap()
}

/// The redactor of the rules that ship.
fn redactor() -> Redactor {
    Redactor::new("{}", &[]).unwrap()
}

/// The URL of a collector that lets a service in by the token in its
/// query, and the key in its header, each a handle.
fn secrets() -> [Secret; 2] {
    let url = format!("https://user:pass@collector.example:4318/v1/traces?token={TOKEN}");
    [
        Secret::new(url.as_bytes(), Some("COLLECTOR")),
        Secret::new(format!("Bearer {TOKEN}").as_bytes(), None),
    ]
}

/// An endpoint of `encoding`, its address and its header each secret.
fn endpoint(given: &str) -> Endpoint {
    let [url, key] = secrets();
    Endpoint::new(given, &[&url, &key]).unwrap()
}

fn json_endpoint() -> Endpoint {
    endpoint(
        r#"{ "encoding": "json", "url": [{ "secret": 0 }], "headers": [["authorization", 1]] }"#,
    )
}

/// The failure `answer` is, as its kind and its message.
fn failed<T: fmt::Debug>(answer: Result<T, Failure>) -> (&'static str, String) {
    let failure = answer.unwrap_err();
    (failure.kind, failure.message)
}

fn tracer(described: &str) -> Tracer {
    Tracer::new(described, &json_endpoint(), &redactor()).unwrap()
}

#[test]
fn a_header_of_trace_context_is_read_or_refused_by_its_kind() {
    let read: Json = serde_json::from_str(&traceparent(PARENT).unwrap()).unwrap();
    assert_eq!(read["written"], PARENT);
    assert_eq!(failed(traceparent("x")).0, "malformed");
    let state: Json = serde_json::from_str(&tracestate(r#"["a=1", "b=2"]"#).unwrap()).unwrap();
    assert_eq!(
        state,
        json!({ "members": [["a", "1"], ["b", "2"]], "written": "a=1,b=2" })
    );
    assert_eq!(failed(tracestate(r#"["A=1"]"#)).0, "key");
    assert_eq!(failed(tracestate("{}")).0, "request");
    assert_eq!(received("[]").unwrap(), "null");
    assert_eq!(failed(received("{}")).0, "request");
}

#[test]
fn a_context_is_carried_on_as_it_was_handed_back() {
    let handed = format!(r#"{{ "traceparent": "{PARENT}", "tracestate": "a=1" }}"#);
    assert_eq!(
        carried(&handed).unwrap(),
        format!(r#"[["traceparent","{PARENT}"],["tracestate","a=1"]]"#)
    );
    let plain = format!(r#"{{ "traceparent": "{PARENT}" }}"#);
    assert_eq!(
        carried(&plain).unwrap(),
        format!(r#"[["traceparent","{PARENT}"]]"#)
    );
    assert_eq!(failed(carried(r#"{ "traceparent": "x" }"#)).0, "malformed");
    assert_eq!(
        failed(carried(r#"{ "traceparent": "x", "tracestate": "A" }"#)).0,
        "malformed"
    );
    let unread = format!(r#"{{ "traceparent": "{PARENT}", "tracestate": "A=1" }}"#);
    assert_eq!(failed(carried(&unread)).0, "key");
    assert_eq!(failed(carried("[]")).0, "request");
}

#[test]
fn an_endpoint_and_its_exports_show_the_host_alone() {
    let endpoint = json_endpoint();
    assert_eq!(endpoint.host(), "collector.example");
    let shown = format!("{endpoint:?}");
    assert_eq!(
        shown,
        r#"Endpoint { encoding: Json, host: "collector.example", .. }"#
    );
    let tracer = Tracer::new(r#"{ "service": "notes" }"#, &endpoint, &redactor()).unwrap();
    let span = tracer
        .begin(
            r#"{ "name": "work", "kind": "internal" }"#,
            &[7; 24],
            at(1000),
        )
        .unwrap()
        .unwrap();
    span.end(Duration::from_millis(1));
    let export = tracer.take().unwrap();
    assert_eq!(
        (export.signal(), export.records(), export.host()),
        ("traces", 1, "collector.example")
    );
    let request: Json = serde_json::from_str(&export.request()).unwrap();
    assert_eq!(
        request,
        json!({
            "method": "POST",
            "url": [{ "secret": 0 }],
            "headers": [
                ["content-type", "application/json"],
                ["authorization", [{ "secret": 1 }]],
            ],
            "most": 65536,
        })
    );
    let held: Vec<&[u8]> = export.secrets().iter().map(Secret::expose).collect();
    let [url, key] = secrets();
    assert_eq!(held, [url.expose(), key.expose()]);
    assert_ne!(export.body(), b"");
    for shown in [
        format!("{export:?}"),
        format!("{tracer:?}"),
        format!("{span:?}"),
        export.request(),
        format!("{:?}", export.secrets()),
    ] {
        for hidden in [TOKEN, "user", "pass", "4318", "/v1/traces"] {
            assert!(!shown.contains(hidden), "{shown} shows {hidden}");
        }
    }
    assert_eq!(
        format!("{export:?}"),
        r#"Export { signal: Traces, records: 1, host: "collector.example", .. }"#
    );
}

#[test]
fn an_endpoint_over_grpc_names_its_signal_and_no_other_does() {
    let grpc = endpoint(
        r#"{ "encoding": "grpc", "signal": "logs", "url": "https://collector.example:4317" }"#,
    );
    let logger = Logger::new(r#"{ "service": "notes" }"#, &grpc, &redactor()).unwrap();
    logger
        .emit(r#"{ "severity": "info", "body": "hello" }"#, at(1))
        .unwrap();
    // The whole address is a secret, however it was handed over.
    let export = logger.take().unwrap();
    let request: Json = serde_json::from_str(&export.request()).unwrap();
    assert_eq!(request["url"], json!([{ "secret": 0 }]));
    assert_eq!(
        export.secrets()[0].expose(),
        b"https://collector.example:4317/opentelemetry.proto.collector.logs.v1.LogsService/Export"
    );
    let [url, key] = secrets();
    let refused = |given: &str| failed(Endpoint::new(given, &[&url, &key]));
    let unsaid = "an endpoint names the signal it sends over grpc alone";
    assert_eq!(refused(r#"{ "encoding": "grpc", "url": "x" }"#).1, unsaid);
    assert_eq!(
        refused(r#"{ "encoding": "json", "signal": "logs", "url": "x" }"#).1,
        unsaid
    );
    assert_eq!(
        refused(r#"{ "encoding": "grpc", "signal": "spans", "url": "x" }"#).1,
        "the signal is none of traces, metrics and logs"
    );
    assert_eq!(
        refused(r#"{ "encoding": "xml", "url": "x" }"#).1,
        "the encoding is none of json, protobuf and grpc"
    );
    assert_eq!(
        refused(r#"{ "encoding": "json", "url": [{ "secret": 2 }] }"#).0,
        "request"
    );
    assert_eq!(
        refused(r#"{ "encoding": "json", "url": "x", "headers": [["a", 2]] }"#).0,
        "request"
    );
    assert_eq!(refused("[]").0, "request");
    let protobuf = endpoint(r#"{ "encoding": "protobuf", "url": "https://collector.example" }"#);
    assert_eq!(
        format!("{protobuf:?}"),
        r#"Endpoint { encoding: Protobuf, host: "collector.example", .. }"#
    );
}

#[test]
fn a_tracer_holds_no_more_bytes_than_it_is_told() {
    // A span of a name of one letter counts for 257.
    for (bytes, held) in [(257, 1), (256, 0)] {
        let tracer = tracer(&format!(
            r#"{{ "service": "notes", "limits": {{ "bytes": {bytes} }} }}"#
        ));
        let begun = r#"{ "name": "a", "kind": "internal" }"#;
        let span = tracer.begin(begun, &[1; 24], at(1000)).unwrap().unwrap();
        span.end(Duration::from_millis(1));
        assert_eq!(tracer.pending(), held);
    }
}

#[test]
fn an_endpoint_whose_secret_is_bound_elsewhere_is_refused_as_it_is_made() {
    let [url, key] = secrets();
    let key = Secret::new(key.expose(), Some("COLLECTOR_KEY"));
    let given = r#"{ "encoding": "json", "url": "https://collector.example/v1/traces", "headers": [["authorization", 1]] }"#;
    let bound = |host: &str| key.clone().bound_to(&[host], false).unwrap();
    let here = bound("collector.example");
    let made = Endpoint::new(given, &[&url, &here]).unwrap();
    // The host sends the export, and is handed the key as it was bound.
    let logger = Logger::new(r#"{ "service": "notes" }"#, &made, &redactor()).unwrap();
    logger
        .emit(r#"{ "severity": "info", "body": "hello" }"#, at(1))
        .unwrap();
    let export = logger.take().unwrap();
    assert_eq!(
        export.secrets()[0].expose(),
        b"https://collector.example/v1/traces"
    );
    assert!(export.secrets()[1].same(&here));
    let there = bound("other.example");
    let refused = Endpoint::new(given, &[&url, &there]).unwrap_err();
    assert_eq!(refused.kind, "misdirected");
    assert_eq!(refused.detail["secret"], "COLLECTOR_KEY");
    assert_eq!(refused.detail["host"], "collector.example");
    assert!(!format!("{refused:?}").contains(TOKEN));
}

#[test]
fn a_span_says_what_it_is_until_it_ends() {
    let described = r#"{
        "service": "notes",
        "resource": [{ "key": "version", "text": "1" }],
        "limits": { "records": 4, "batch": 2, "attributes": 11, "value": 64, "wait_ms": 10, "series": 3 },
        "scope": { "name": "mine", "version": "1.0" }
    }"#;
    let tracer = tracer(described);
    let parent = format!(r#"{{ "traceparent": "{PARENT}", "tracestate": "a=1" }}"#);
    let begun = format!(r#"{{ "name": "work", "kind": "server", "parent": {parent} }}"#);
    let span = tracer.begin(&begun, &[1; 8], at(1000)).unwrap().unwrap();
    let context: Json = serde_json::from_str(&span.context()).unwrap();
    assert_eq!(context["trace_id"], "0af7651916cd43dd8448eb211c80319c");
    assert_eq!(context["span_id"], "0101010101010101");
    assert_eq!(
        (context["remote"].clone(), context["tracestate"].clone()),
        (json!(false), json!("a=1"))
    );
    assert!(span.is_recording());
    span.name("renamed");
    let attributes = r#"[
        { "key": "text", "text": "a" }, { "key": "int", "int": 1 }, { "key": "bool", "bool": true },
        { "key": "double", "double": 0.5 }, { "key": "nan", "double": "NaN" },
        { "key": "up", "double": "Infinity" }, { "key": "down", "double": "-Infinity" },
        { "key": "texts", "texts": ["a"] }, { "key": "ints", "ints": [1, 2] },
        { "key": "bools", "bools": [true] }, { "key": "doubles", "doubles": [0.5, "NaN"] }
    ]"#;
    span.set(attributes).unwrap();
    assert_eq!(
        failed(span.set(r#"[{ "key": "x", "double": "many" }]"#)).1,
        "a double is a number, NaN, Infinity or -Infinity"
    );
    assert_eq!(
        failed(span.set(r#"[{ "key": "x", "int": 1, "bool": true }]"#)).1,
        "an attribute gives one of text, int, bool and double, or a list of one of them"
    );
    assert_eq!(
        failed(span.set(r#"[{ "key": "x" }]"#)).1,
        "an attribute gives one of text, int, bool and double, or a list of one of them"
    );
    assert_eq!(
        failed(span.set(r#"[{ "key": "x", "doubles": [1, "many"] }]"#)).1,
        "a double is a number, NaN, Infinity or -Infinity"
    );
    assert_eq!(
        failed(span.set(r#"[{ "key": "x", "texts": ["a", 1] }]"#)).0,
        "request"
    );
    assert_eq!(failed(span.set("{}")).0, "request");
    for status in [r#""unset""#, r#""ok""#, r#"{ "error": "broke" }"#] {
        span.status(status).unwrap();
    }
    assert_eq!(
        failed(span.status(r#""bad""#)).1,
        "a status is unset, ok or { error }"
    );
    assert_eq!(failed(span.status("1")).0, "request");
    assert!(format!("{span:?}").contains("recording: true"));
    span.end(Duration::from_millis(1));
    span.end(Duration::from_millis(1));
    span.name("late");
    span.set("[]").unwrap();
    span.status(r#""ok""#).unwrap();
    assert!(!span.is_recording());
    assert_eq!(tracer.pending(), 1);
    // A child of a span begun here is a child of one that is not remote.
    let local = span.context();
    let child = format!(r#"{{ "name": "child", "kind": "internal", "parent": {local} }}"#);
    let made = tracer.begin(&child, &[2; 8], at(1010)).unwrap().unwrap();
    made.end(Duration::from_millis(1));
    let body: Json = serde_json::from_slice(tracer.take().unwrap().body()).unwrap();
    let spans = &body["resourceSpans"][0]["scopeSpans"][0]["spans"];
    assert_eq!(
        (spans[0]["flags"].clone(), spans[1]["flags"].clone()),
        (json!(769), json!(257))
    );
    assert_eq!(spans[0]["name"], "renamed");
    let said = |key: &str| {
        let attributes = spans[0]["attributes"].as_array().unwrap();
        let found = attributes.iter().find(|said| said["key"] == key).unwrap();
        found["value"]["arrayValue"]["values"].clone()
    };
    assert_eq!(said("texts"), json!([{ "stringValue": "a" }]));
    assert_eq!(
        said("ints"),
        json!([{ "intValue": "1" }, { "intValue": "2" }])
    );
    assert_eq!(said("bools"), json!([{ "boolValue": true }]));
    assert_eq!(
        said("doubles"),
        json!([{ "doubleValue": 0.5 }, { "doubleValue": "NaN" }])
    );
}

#[test]
fn a_span_is_begun_of_a_kind_with_enough_random_bytes() {
    let tracer = tracer(r#"{ "service": "notes", "restarting": true }"#);
    let refused = |begun: &str| failed(tracer.begin(begun, &[1; 24], at(1)));
    assert_eq!(
        refused(r#"{ "name": "x", "kind": "worker" }"#).1,
        "the kind is none of internal, server, client, producer and consumer"
    );
    assert_eq!(
        refused(r#"{ "name": "x", "kind": "server", "parent": { "traceparent": "x" } }"#).0,
        "malformed"
    );
    assert_eq!(refused("[]").0, "request");
    assert!(
        tracer
            .begin(r#"{ "name": "x", "kind": "client" }"#, &[1; 23], at(1))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        serde_json::from_str::<Json>(&tracer.counts()).unwrap(),
        json!({ "ended": 0, "dropped": 0, "undrawn": 1, "sent": 0, "rejected": 0, "failed": 0 })
    );
    let headers = format!(r#"[["traceparent", "{PARENT}"]]"#);
    assert_eq!(tracer.carried_on(&headers).unwrap(), "null");
    assert_eq!(failed(tracer.carried_on("{}")).0, "request");
    let carrying = self::tracer(r#"{ "service": "notes" }"#);
    let carried: Json = serde_json::from_str(&carrying.carried_on(&headers).unwrap()).unwrap();
    assert_eq!(carried["remote"], true);
    assert!(!carrying.due(at(1)));
    assert!(carrying.take().is_none());
}

#[test]
fn a_configuration_holds_what_its_own_reads_alone() {
    let endpoint = json_endpoint();
    let redactor = redactor();
    let refused = |described: &str| failed(Tracer::new(described, &endpoint, &redactor));
    assert_eq!(
        refused(r#"{ "service": "notes", "temporality": "delta" }"#).1,
        "a tracer reads what is its own alone: restarting is a tracer's, and a meter names its temporality"
    );
    assert_eq!(
        refused(r#"{ "service": "notes", "resource": [{ "key": "x" }] }"#).0,
        "request"
    );
    assert_eq!(refused("[]").0, "request");
    let logged = |described: &str| failed(Logger::new(described, &endpoint, &redactor));
    assert_eq!(
        logged(r#"{ "service": "notes", "restarting": true }"#).0,
        "request"
    );
    assert_eq!(
        logged(r#"{ "service": "notes", "resource": [{ "key": "x" }] }"#).0,
        "request"
    );
    let metered = |described: &str| failed(Meter::new(described, &redactor, at(1)));
    assert_eq!(metered(r#"{ "service": "notes" }"#).0, "request");
    assert_eq!(
        metered(r#"{ "service": "notes", "temporality": "weekly" }"#).1,
        "the temporality is none of delta and cumulative"
    );
    assert_eq!(
        metered(r#"{ "service": "notes", "temporality": "delta", "resource": [{ "key": "x" }] }"#)
            .0,
        "request"
    );
}

/// A tracer that took two spans, and settles what took them with
/// `answer`, its body `body`.
fn settled(answer: &str, body: &[u8]) -> Result<usize, Failure> {
    let tracer = tracer(r#"{ "service": "notes" }"#);
    for name in ["one", "two"] {
        let begun = format!(r#"{{ "name": "{name}", "kind": "internal" }}"#);
        tracer
            .begin(&begun, &[3; 24], at(1))
            .unwrap()
            .unwrap()
            .end(Duration::from_millis(1));
    }
    let export = tracer.take().unwrap();
    tracer.settle(export.records(), answer, body)
}

#[test]
fn a_collector_s_answer_is_counted_or_refused_by_its_kind() {
    assert_eq!(settled(r#"{ "status": 200 }"#, b"{}"), Ok(2));
    let partial = br#"{ "partialSuccess": { "rejectedSpans": 1 } }"#;
    assert_eq!(
        settled(r#"{ "status": 200, "headers": [] }"#, partial),
        Ok(1)
    );
    let refused = settled(r#"{ "status": 503 }"#, b"").unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        (
            "refused",
            "the collector answered 503, and 2 spans were lost"
        )
    );
    assert_eq!(
        refused.detail,
        serde_json::from_value::<serde_json::Map<String, Json>>(
            json!({ "records": 2, "may_pass": true, "status": 503 })
        )
        .unwrap()
    );
    let grpc = settled(
        r#"{ "status": 200, "headers": [["grpc-status", "3"]] }"#,
        b"",
    )
    .unwrap_err();
    assert_eq!(
        (
            grpc.kind,
            grpc.detail["status"].clone(),
            grpc.detail["may_pass"].clone()
        ),
        ("failed", json!(3), json!(false))
    );
    let unanswered = settled(r#"{ "unanswered": "timed_out" }"#, b"").unwrap_err();
    assert_eq!(
        (unanswered.kind, unanswered.message.as_str()),
        (
            "unanswered",
            "the collector did not answer (timed_out), and 2 spans were lost"
        )
    );
    assert!(!unanswered.detail.contains_key("status"));
    assert_eq!(
        failed(settled(r#"{ "unanswered": "lost" }"#, b"")).1,
        "the way a request went unanswered is none of unsendable, refused, unconnected, broken and timed_out"
    );
    assert_eq!(
        failed(settled(r#"{ "status": 200, "more": 1 }"#, b"")).0,
        "request"
    );
}

#[test]
fn a_meter_counts_and_measures_and_sends_what_it_read() {
    let redactor = redactor();
    let described = r#"{ "service": "notes", "temporality": "cumulative", "scope": { "name": "mine" },
        "resource": [{ "key": "region", "text": "eu" }] }"#;
    let meter = Meter::new(described, &redactor, at(1000)).unwrap();
    let counter = meter.counter("requests", "", "");
    counter
        .add(2, r#"[{ "key": "route", "text": "/" }]"#)
        .unwrap();
    assert_eq!(failed(counter.add(1, "{}")).0, "request");
    let histogram = meter.histogram("sizes", "", "", "[1, 2]").unwrap();
    histogram.record(1.5, "[]").unwrap();
    assert_eq!(failed(histogram.record(1.0, "{}")).0, "request");
    drop(meter.histogram("spread", "", "", "null").unwrap());
    assert_eq!(failed(meter.histogram("bad", "", "", "{}")).0, "request");
    assert_eq!(
        meter.prometheus(at(2000)),
        "# TYPE requests_total counter\nrequests_total{route=\"/\"} 2\n# TYPE sizes histogram\nsizes_bucket{le=\"1\"} 0\nsizes_bucket{le=\"2\"} 1\nsizes_bucket{le=\"+Inf\"} 1\nsizes_sum 1.5\nsizes_count 1\n"
    );
    let endpoint = endpoint(r#"{ "encoding": "protobuf", "url": [{ "secret": 0 }] }"#);
    let export = meter.take(&endpoint, at(2000)).unwrap();
    assert_eq!(
        (export.signal(), export.records(), export.host()),
        ("metrics", 2, "collector.example")
    );
    assert_eq!(meter.settle(2, r#"{ "status": 200 }"#, b""), Ok(2));
    assert_eq!(failed(meter.settle(2, "[]", b"")).0, "request");
    assert_eq!(
        failed(meter.settle(2, r#"{ "status": 500 }"#, b"")).0,
        "refused"
    );
    assert_eq!(
        serde_json::from_str::<Json>(&meter.counts()).unwrap()["sent"],
        2
    );
    for shown in [
        format!("{meter:?}"),
        format!("{counter:?}"),
        format!("{histogram:?}"),
    ] {
        assert!(!shown.contains("route"), "{shown}");
    }
    assert_eq!(format!("{counter:?}"), r#"Counter("requests")"#);
}

#[test]
fn a_logger_keeps_each_record_in_the_span_it_was_written_in() {
    let logger = Logger::new(
        r#"{ "service": "notes", "limits": { "batch": 1 },
        "resource": [{ "key": "region", "text": "eu" }] }"#,
        &json_endpoint(),
        &redactor(),
    )
    .unwrap();
    let emitted = format!(
        r#"{{ "severity": "warn", "body": "password=hunter2", "attributes": [{{ "key": "a", "int": 1 }}], "context": {{ "traceparent": "{PARENT}" }} }}"#
    );
    logger.emit(&emitted, at(5)).unwrap();
    assert!(logger.due(at(5)));
    assert_eq!(logger.pending(), 1);
    assert!(!format!("{logger:?}").contains("hunter2"));
    let refused = |emitted: &str| failed(logger.emit(emitted, at(5)));
    assert_eq!(
        refused(r#"{ "severity": "loud", "body": "x" }"#).1,
        "the severity is none of trace, debug, info, warn, error and fatal"
    );
    assert_eq!(
        refused(r#"{ "severity": "info", "body": "x", "attributes": [{ "key": "x" }] }"#).0,
        "request"
    );
    assert_eq!(
        refused(r#"{ "severity": "info", "body": "x", "context": { "traceparent": "x" } }"#).0,
        "malformed"
    );
    assert_eq!(refused("[]").0, "request");
    let export = logger.take().unwrap();
    let body = String::from_utf8(export.body().to_vec()).unwrap();
    assert!(!body.contains("hunter2"));
    assert!(body.contains(r#""traceId":"0af7651916cd43dd8448eb211c80319c""#));
    assert_eq!(logger.settle(1, r#"{ "status": 200 }"#, b"{}"), Ok(1));
    assert_eq!(failed(logger.settle(1, "[]", b"")).0, "request");
    assert_eq!(
        failed(logger.settle(1, r#"{ "status": 400 }"#, b"")).0,
        "refused"
    );
    assert_eq!(
        serde_json::from_str::<Json>(&logger.counts()).unwrap()["failed"],
        1
    );
}

#[test]
fn what_is_held_is_counted_due_and_shown_without_a_word_of_it() {
    let tracer = tracer(r#"{ "service": "notes", "limits": { "batch": 2 } }"#);
    let logger = Logger::new(
        r#"{ "service": "notes", "limits": { "batch": 2 } }"#,
        &json_endpoint(),
        &redactor(),
    )
    .unwrap();
    assert_eq!((tracer.pending(), logger.pending()), (0, 0));
    assert!(!tracer.due(at(1)) && !logger.due(at(1)));
    for random in [[1; 24], [2; 24]] {
        tracer
            .begin(r#"{ "name": "x", "kind": "internal" }"#, &random, at(1))
            .unwrap()
            .unwrap()
            .end(Duration::from_millis(1));
        logger
            .emit(r#"{ "severity": "info", "body": "x" }"#, at(1))
            .unwrap();
    }
    assert_eq!((tracer.pending(), logger.pending()), (2, 2));
    assert!(tracer.due(at(2)) && logger.due(at(2)));
    assert!(format!("{tracer:?}").contains("pending: 2"));
    assert!(format!("{logger:?}").contains("pending: 2"));
    let meter = Meter::new(
        r#"{ "service": "notes", "temporality": "delta", "scope": { "name": "mine", "version": "1" } }"#,
        &redactor(),
        at(1),
    )
    .unwrap();
    let histogram = meter.histogram("sizes", "", "", "[1]").unwrap();
    histogram.record(0.5, "[]").unwrap();
    assert_eq!(format!("{histogram:?}"), r#"Histogram("sizes")"#);
    assert!(format!("{meter:?}").contains("instruments: 1"));
    let body: Json =
        serde_json::from_slice(meter.take(&json_endpoint(), at(2)).unwrap().body()).unwrap();
    assert_eq!(
        body["resourceMetrics"][0]["scopeMetrics"][0]["scope"],
        json!({ "name": "mine", "version": "1" })
    );
}

/// The start and the end of the one span `tracer` holds, in nanoseconds since
/// the Unix epoch.
fn times(tracer: &Tracer) -> [Json; 2] {
    let body: Json = serde_json::from_slice(tracer.take().unwrap().body()).unwrap();
    let span = &body["resourceSpans"][0]["scopeSpans"][0]["spans"][0];
    ["startTimeUnixNano", "endTimeUnixNano"].map(|name| span[name].clone())
}

#[test]
fn a_span_lasts_to_the_nanosecond_from_the_instant_it_was_begun_at() {
    let tracer = tracer(r#"{ "service": "notes" }"#);
    let begun = |now: Instant| {
        let asked = r#"{ "name": "query", "kind": "internal" }"#;
        tracer.begin(asked, &[1; 24], now).unwrap().unwrap()
    };
    begun(at(1000)).end(Duration::from_nanos(300_001));
    assert_eq!(times(&tracer), [json!("1000000000"), json!("1000300001")]);
    begun(at(1000)).end(Duration::ZERO);
    assert_eq!(times(&tracer), [json!("1000000000"), json!("1000000000")]);
    // One that lasts past the last instant ends at it.
    begun(at(1000)).end(Duration::MAX);
    let last = Timestamp::MAX.as_nanosecond();
    let last = u64::try_from(last).map_or(json!("0"), |last| json!(last.to_string()));
    assert_eq!(times(&tracer)[1], last);
}

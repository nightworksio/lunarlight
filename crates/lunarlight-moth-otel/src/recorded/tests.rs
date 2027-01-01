use std::sync::Arc;

use lunarlight_http::{Headers, Method, Response};
use lunarlight_log::field;
use lunarlight_moth::{Logger as Lines, Then};
use lunarlight_redact::Redactor;
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};
use lunarlight_trace::{Endpoint, Logging};
use serde_json::{Value as Json, json};

use super::*;
use crate::AppOtel;
use crate::testing::{COLLECTOR, at, tracer};

/// A handler that logs a line with fields, a credential's among them.
async fn placed(logger: Lines) -> &'static str {
    let tags = vec!["gift".to_owned(), "fragile".to_owned()];
    logger
        .with([field("order.tags", tags), field("api_key", "k-7f3a")])
        .warning("placed late");
    "placed"
}

#[test]
fn each_line_is_a_record_in_its_request_s_span_with_its_fields_sent_once_answered() {
    let redactor = Redactor::builder().build().unwrap();
    let logger =
        Logging::new("orders", Endpoint::json(COLLECTOR), redactor).start(StoppedClock::at(at(0)));
    let took = Response::new(200, Headers::new(), "{}");
    let collector = Arc::new(ScriptedHttp::default().answering(Method::Post, COLLECTOR, took));
    let (tracer, _) = tracer();
    let app = App::new(())
        .traced(&tracer, Arc::new(ScriptedHttp::default()))
        .recorded(&logger, Arc::clone(&collector))
        .post("/orders", placed)
        .unwrap();
    let request = http::Request::post("/orders")
        .body(Vec::<u8>::new())
        .unwrap();
    answered(app.answer(request)).unwrap();
    let span: Json = serde_json::from_slice(&tracer.take().unwrap().request().body).unwrap();
    let span = &span["resourceSpans"][0]["scopeSpans"][0]["spans"][0];
    assert_eq!(logger.pending(), 2);
    let after = app.afterwards(Then::Stops).unwrap();
    answered(after).unwrap();
    collector.finish().unwrap();
    assert_eq!(logger.counts().sent, 2);

    let sent: Json = serde_json::from_slice(&collector.sent()[0].body).unwrap();
    let records = &sent["resourceLogs"][0]["scopeLogs"][0]["logRecords"];
    let line = &records[0];
    assert_eq!(line["body"], json!({ "stringValue": "placed late" }));
    assert_eq!(line["severityText"], "WARN");
    assert_eq!(
        line["attributes"],
        json!([
            { "key": "moth.request.id", "value": { "stringValue": "1" } },
            { "key": "order.tags", "value": { "arrayValue": { "values": [
                { "stringValue": "gift" }, { "stringValue": "fragile" },
            ] } } },
            { "key": "api_key", "value": { "stringValue": "[REDACTED]" } },
        ])
    );
    assert_eq!(records[1]["severityText"], "INFO");
    for record in [line, &records[1]] {
        assert_eq!(record["traceId"], span["traceId"]);
        assert_eq!(record["spanId"], span["spanId"]);
    }
}

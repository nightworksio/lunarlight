use lunarlight_http::trace_context::read_traceparent;
use lunarlight_http::{Headers, Method};
use lunarlight_secret::REDACTED;
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};
use serde_json::json;

use super::*;
use crate::testing::{COLLECTOR, Rules, at};

/// A logger of the service `notes`, sent to [`COLLECTOR`], on a clock at
/// [`at`]`(0)`, and the clock.
fn logger(limits: Limits) -> (Logger, StoppedClock) {
    let clock = StoppedClock::at(at(0));
    let logging = Logging::new("notes", Endpoint::json(COLLECTOR), Rules::shipped())
        .resource("deployment.environment", "test")
        .limits(limits);
    (logging.start(clock.clone()), clock)
}

#[test]
fn each_severity_is_the_first_number_of_its_range() {
    assert_eq!(Severity::ALL.map(Severity::number), [1, 5, 9, 13, 17, 21]);
    assert_eq!(
        Severity::ALL.map(Severity::text),
        ["TRACE", "DEBUG", "INFO", "WARN", "ERROR", "FATAL"]
    );
    assert_eq!(
        Severity::ALL.map(Severity::name),
        ["trace", "debug", "info", "warn", "error", "fatal"]
    );
    assert!(Severity::Error > Severity::Warn);
}

#[test]
fn a_record_counts_for_its_body_and_its_attributes() {
    // The record's 256, its body's 4, and 64, 1 and 2 of its attribute.
    for (bytes, held) in [(327, 1), (326, 0)] {
        let (logger, _) = logger(Limits::new().bytes(bytes));
        logger.emit(Severity::Info, "body", [("k", "va")], None);
        assert_eq!(logger.pending(), held);
        assert_eq!(logger.counts().dropped, u64::from(held == 0));
    }
}

#[test]
fn a_record_carries_the_trace_and_the_span_it_was_written_in() {
    let (logger, clock) = logger(Limits::new());
    let context =
        read_traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01").unwrap();
    clock.set(at(3));
    logger.emit(
        Severity::Warn,
        "slow password=swordfish",
        [("password", "swordfish"), ("note.id", "7")],
        Some(&context),
    );
    logger.emit(Severity::Info, "started", [("a", 1_i64)], None);
    assert_eq!(logger.pending(), 2);
    let export = logger.take().unwrap();
    assert_eq!((export.signal(), export.records()), (Signal::Logs, 2));
    let sent: serde_json::Value = serde_json::from_slice(&export.request().body).unwrap();
    let scope = &sent["resourceLogs"][0]["scopeLogs"][0];
    assert_eq!(scope["scope"], json!({ "name": "lunarlight-trace" }));
    let first = &scope["logRecords"][0];
    assert_eq!(
        first,
        &json!({
            "timeUnixNano": "1797238803000000000",
            "observedTimeUnixNano": "1797238803000000000",
            "severityNumber": 13,
            "severityText": "WARN",
            "body": { "stringValue": format!("slow password={REDACTED}") },
            "attributes": [
                { "key": "password", "value": { "stringValue": REDACTED } },
                { "key": "note.id", "value": { "stringValue": "7" } },
            ],
            "flags": 1,
            "traceId": "4bf92f3577b34da6a3ce929d0e0e4736",
            "spanId": "00f067aa0ba902b7",
        })
    );
    let second = &scope["logRecords"][1];
    assert_eq!(second.get("traceId"), None);
    assert_eq!(second.get("flags"), None);
    assert_eq!(
        sent["resourceLogs"][0]["resource"]["attributes"][1]["key"],
        "deployment.environment"
    );
}

#[test]
fn a_record_past_the_most_held_is_dropped_and_what_is_held_is_flushed() {
    let (logger, clock) = logger(Limits::new().records(1).batch(1));
    logger.emit(Severity::Info, "kept", [("a", "b")], None);
    logger.emit(Severity::Info, "dropped", [("a", "b")], None);
    assert_eq!((logger.counts().ended, logger.counts().dropped), (1, 1));
    assert!(logger.due());
    clock.set(at(10));
    let took = lunarlight_http::Response::new(200, Headers::new(), "{}");
    let http = ScriptedHttp::default().answering(Method::Post, COLLECTOR, took);
    assert_eq!(answered(logger.flush(&http)).unwrap(), Ok(1));
    http.finish().unwrap();
    assert_eq!(logger.counts().sent, 1);
    assert!(!logger.due());
    assert!(logger.take().is_none());
    let refused = lunarlight_http::Response::new(400, Headers::new(), "");
    logger.emit(Severity::Info, "again", [("a", "b")], None);
    let export = logger.take().unwrap();
    let settled = logger.settle(export.records(), &Ok(refused));
    assert_eq!(settled.unwrap_err().signal(), Signal::Logs);
    assert_eq!(logger.counts().failed, 1);
}

#[test]
fn a_record_is_made_of_its_parts_and_shows_no_word_of_them() {
    let context =
        read_traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-00").unwrap();
    let parts = LogParts {
        time: 7,
        severity: Severity::Error,
        body: "token hunter2".to_owned(),
        attributes: vec![
            ("a".to_owned(), Value::from(1_i64)),
            ("b".to_owned(), Value::from(2_i64)),
        ],
        context: Some(context.clone()),
    };
    let record = LogRecord::of(
        &Rules::knowing("hunter2"),
        Limits::new().attributes(1).value(8),
        parts,
    );
    assert_eq!(record.time(), 7);
    assert_eq!(record.severity(), Severity::Error);
    assert_eq!(record.body(), "token [R");
    assert_eq!(record.attributes().len(), 1);
    assert_eq!(record.dropped(), 1);
    assert_eq!(record.trace_id(), Some(context.trace_id()));
    assert_eq!(record.span_id(), Some(context.span_id()));
    assert_eq!(record.flags(), 0);
    let shown = format!("{record:?}");
    assert!(shown.starts_with("LogRecord { severity: Error, trace: Some(TraceId("));
    assert!(!shown.contains("token"));
}

#[test]
fn a_logger_and_its_logging_show_no_credential() {
    let logging = Logging::new(
        "notes",
        Endpoint::json(COLLECTOR).header(
            "authorization",
            lunarlight_secret::Secret::new("Bearer hunter2".to_owned()),
        ),
        Rules::shipped(),
    )
    .scope(Scope::new("acme"));
    let shown = format!("{logging:?}");
    assert!(shown.starts_with(r#"Logging { service: "notes", endpoint: Endpoint { encoding: Json, host: "collector.example", .. }"#));
    assert!(!shown.contains("hunter2"));
    let logger = logging.start(StoppedClock::at(at(0)));
    logger.emit(Severity::Debug, "a", [("k", "v")], None);
    assert!(format!("{logger:?}").contains("pending: 1"));
}

#[test]
fn a_record_is_due_once_it_has_waited_as_long_as_the_limits_let_it() {
    let limits = Limits::new()
        .batch(10)
        .wait(std::time::Duration::from_secs(5));
    let (logger, clock) = logger(limits);
    clock.set(at(100));
    logger.emit(Severity::Info, "waiting", [("a", "b")], None);
    clock.set(at(104));
    assert!(!logger.due());
    clock.set(at(105));
    assert!(logger.due());
}

#[test]
fn a_record_that_dropped_attributes_says_how_many_in_json() {
    let (logger, _) = logger(Limits::new().attributes(1));
    logger.emit(Severity::Info, "two", [("a", 1_i64), ("b", 2_i64)], None);
    let export = logger.take().unwrap();
    let sent: serde_json::Value = serde_json::from_slice(&export.request().body).unwrap();
    let record = &sent["resourceLogs"][0]["scopeLogs"][0]["logRecords"][0];
    assert_eq!(record["droppedAttributesCount"], 1);
}

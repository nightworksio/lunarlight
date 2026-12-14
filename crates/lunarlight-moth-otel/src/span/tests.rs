use lunarlight_testkit::FakeRandom;

use super::*;
use crate::context::read_traceparent;
use crate::testing::{at, spans, started, tracer, tracing};
use crate::tracer::Limits;

#[test]
fn each_kind_and_status_is_the_number_otlp_writes() {
    let all = [
        Kind::Internal,
        Kind::Server,
        Kind::Client,
        Kind::Producer,
        Kind::Consumer,
    ];
    assert_eq!(all.map(Kind::number), [1, 2, 3, 4, 5]);
    assert_eq!(
        all.map(Kind::name),
        ["internal", "server", "client", "producer", "consumer"]
    );
    let statuses = [
        Status::Unset,
        Status::Ok,
        Status::Error("hunter2".to_owned()),
    ];
    assert_eq!(statuses.each_ref().map(Status::number), [0, 1, 2]);
    let shown = statuses.each_ref().map(|status| format!("{status:?}"));
    assert_eq!(shown, ["Unset", "Ok", "Error"]);
}

#[test]
fn a_span_keeps_what_it_is_told_from_when_it_began_to_when_it_ended() {
    let (tracer, clock) = tracer();
    let mut span = tracer.begin("GET", Kind::Server, None).unwrap();
    assert!(span.is_recording());
    span.name("GET /notes/{id}");
    span.set("note.id", "7");
    span.set("note.id", "8");
    span.set("password", "swordfish");
    clock.set(at(2));
    span.end();
    let export = tracer.take().unwrap();
    let sent = &spans(&export)[0];
    assert_eq!(sent["name"], "GET /notes/{id}");
    assert_eq!(sent["startTimeUnixNano"], "1797238800000000000");
    assert_eq!(sent["endTimeUnixNano"], "1797238802000000000");
    assert_eq!(
        sent["attributes"],
        serde_json::json!([
            { "key": "note.id", "value": { "stringValue": "8" } },
            { "key": "password", "value": { "stringValue": "[REDACTED]" } },
        ])
    );
}

#[test]
fn an_attribute_past_the_most_is_counted_and_not_kept() {
    let (tracer, _) = started(
        tracing().limits(Limits::new().attributes(1)),
        FakeRandom::seeded(2),
    );
    let mut span = tracer.begin("job", Kind::Internal, None).unwrap();
    span.set("first", 1_i64);
    span.set("second", 2_i64);
    span.set("first", 3_i64);
    span.end();
    let sent = &spans(&tracer.take().unwrap())[0];
    assert_eq!(sent["attributes"][0]["value"]["intValue"], "3");
    assert_eq!(sent["droppedAttributesCount"], 1);
}

#[test]
fn a_status_of_ok_is_final_and_unset_changes_nothing() {
    let (tracer, _) = tracer();
    let mut failed = tracer.begin("failed", Kind::Internal, None).unwrap();
    failed.status(Status::Error("refused with password=swordfish".to_owned()));
    failed.status(Status::Unset);
    failed.end();
    let mut ok = tracer.begin("ok", Kind::Internal, None).unwrap();
    ok.status(Status::Ok);
    ok.status(Status::Error("late".to_owned()));
    ok.end();
    let sent = spans(&tracer.take().unwrap());
    assert_eq!(sent[0]["status"]["code"], 2);
    assert!(
        !sent[0]["status"]["message"]
            .as_str()
            .unwrap()
            .contains("swordfish")
    );
    assert_eq!(sent[1]["status"], serde_json::json!({ "code": 1 }));
}

#[test]
fn a_span_of_a_trace_not_sampled_keeps_nothing_and_shows_its_context() {
    let (tracer, _) = tracer();
    let parent =
        read_traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-00").unwrap();
    let mut span = tracer.begin("GET", Kind::Server, Some(&parent)).unwrap();
    assert!(!span.is_recording());
    assert_eq!(span.context().trace_id(), parent.trace_id());
    assert!(!span.context().is_sampled() && !span.context().is_remote());
    span.name("GET /");
    span.set("note.id", "7");
    span.status(Status::Ok);
    assert!(format!("{span:?}").starts_with("Span { context: SpanContext {"));
    assert!(format!("{span:?}").ends_with("recording: false, .. }"));
    span.end();
    assert_eq!(tracer.pending(), 0);
    assert_eq!(tracer.counts().ended, 0);
}

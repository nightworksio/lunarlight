use lunarlight_http::trace_context::read_traceparent;
use lunarlight_testkit::FakeRandom;

use super::*;
use crate::limits::Limits;
use crate::testing::{at, spans, started, tracer, tracing};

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

#[test]
fn a_record_made_of_its_parts_passes_through_the_redactor_as_a_span_does() {
    let parent =
        read_traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01").unwrap();
    let context = SpanContext::new(
        parent.trace_id(),
        crate::SpanId::from_bytes([5; 8]).unwrap(),
        true,
    );
    let parts = SpanParts {
        name: "GET password=swordfish".to_owned(),
        kind: Kind::Client,
        context: context.clone(),
        parent: Some(parent),
        start: 1,
        end: 2,
        attributes: vec![
            ("password".to_owned(), Value::from("swordfish")),
            ("a".to_owned(), Value::from(1_i64)),
            ("b".to_owned(), Value::from(2_i64)),
        ],
        status: Status::Error("password=swordfish".to_owned()),
    };
    let record = SpanRecord::of(
        &crate::testing::Rules::shipped(),
        Limits::new().attributes(2),
        parts,
    );
    assert_eq!(record.name(), "GET password=[REDACTED]");
    assert_eq!(record.kind(), Kind::Client);
    assert_eq!(record.context(), &context);
    assert_eq!(record.parent().unwrap().to_string(), "00f067aa0ba902b7");
    assert!(record.parent_is_remote());
    assert_eq!((record.start(), record.end()), (1, 2));
    assert_eq!(record.attributes()[0].value(), &Value::from("[REDACTED]"));
    assert_eq!(record.attributes().len(), 2);
    assert_eq!(record.dropped(), 1);
    assert_eq!(
        record.status(),
        &Status::Error("password=[REDACTED]".to_owned())
    );
    let shown = format!("{record:?}");
    assert!(shown.starts_with("SpanRecord { kind: Client, context: SpanContext {"));
    assert!(!shown.contains("swordfish"));
    let ok = SpanParts {
        status: Status::Ok,
        parent: None,
        ..SpanParts {
            name: String::new(),
            kind: Kind::Internal,
            context,
            parent: None,
            start: 0,
            end: 0,
            attributes: Vec::new(),
            status: Status::Unset,
        }
    };
    let record = SpanRecord::of(&crate::testing::Rules::shipped(), Limits::new(), ok);
    assert_eq!(record.status(), &Status::Ok);
    assert_eq!(record.parent(), None);
    assert!(!record.parent_is_remote());
}

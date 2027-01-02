//! What a tracer, a logger and a meter hold and hand over.

use super::{TOKEN, at, rules};
use crate::caller::nightworksio::lunarlight::{redact, secret, trace};
use crate::surface;

/// A collector no vector names.
const COLLECTOR: &str = "https://collector.example/v1/traces";

/// A collector whose header is a secret.
fn collector() -> trace::Endpoint {
    let held = secret::Secret::of_text(TOKEN, None);
    let endpoint = trace::Endpoint::new(
        trace::Encoding::Json,
        &secret::Text::Plain(COLLECTOR.to_owned()),
        &[("authorization".to_owned(), &held)],
    )
    .unwrap();
    assert_eq!(endpoint.host(), "collector.example");
    endpoint
}

/// A service that says no more than its name.
fn service() -> trace::Service {
    surface::typed(r#"{ "service": "s", "resource": [], "limits": {} }"#, &[]).unwrap()
}

/// A tracer of the collector.
fn tracer() -> trace::Tracer {
    let redactor = redact::Redactor::new(&rules()).unwrap();
    trace::Tracer::new(&service(), false, &collector(), &redactor).unwrap()
}

/// A span begun and ended, and taken as a batch.
fn exported(tracer: &trace::Tracer) -> trace::Batch {
    let begun = trace::Begun {
        name: "work".to_owned(),
        kind: trace::SpanKind::Internal,
        parent: None,
    };
    assert_eq!(tracer.pending(), 0);
    let span = tracer.begin(&begun, &[1; 24], at(0)).unwrap().unwrap();
    assert!(span.is_recording());
    span.name("worked");
    span.end(trace::Lasting {
        seconds: 0,
        nanoseconds: 1_000_000,
    });
    assert!(!span.is_recording());
    assert_eq!(tracer.pending(), 1);
    assert!(!tracer.due(at(1)).unwrap(), "it has not waited");
    assert!(tracer.due(at(1_000_000_000_000)).unwrap());
    tracer.take().unwrap()
}

#[test]
fn a_batch_lends_its_credential_as_a_handle() {
    let batch = exported(&tracer());
    assert!(matches!(batch.signal(), trace::Signal::Traces));
    assert_eq!(batch.records(), 1);
    assert_eq!(batch.host(), "collector.example");
    let body = String::from_utf8(batch.body()).unwrap();
    assert!(body.contains("worked"));
    let request = batch.request().unwrap();
    assert_eq!(request.method, "POST");
    // The whole address is a secret, however it was handed over.
    let secret::AnsweredText::Pieces(address) = &request.url else {
        panic!("the address is written plain");
    };
    assert!(
        matches!(&address[..], [secret::AnsweredPiece::Secret(held)] if held.expose() == COLLECTOR.as_bytes())
    );
    assert!(!format!("{request:?}").contains(TOKEN));
    let lent = request.headers.iter().find_map(|(name, text)| match text {
        secret::AnsweredText::Pieces(pieces) if name == "authorization" => pieces.first(),
        _ => None,
    });
    assert!(
        matches!(lent, Some(secret::AnsweredPiece::Secret(held)) if held.expose() == TOKEN.as_bytes())
    );
}

#[test]
fn records_wait_until_they_are_due_and_are_taken_as_logs() {
    let redactor = redact::Redactor::new(&rules()).unwrap();
    let logger = trace::Logger::new(&service(), &collector(), &redactor).unwrap();
    assert_eq!(logger.pending(), 0);
    let emitted = trace::Emitted {
        severity: trace::Severity::Info,
        body: "sent".to_owned(),
        attributes: Vec::new(),
        context: None,
    };
    for _ in 0..2 {
        logger.emit(&emitted, at(0)).unwrap();
    }
    assert_eq!(logger.pending(), 2);
    assert!(!logger.due(at(0)).unwrap(), "none of them has waited");
    assert!(logger.due(at(1_000_000_000_000)).unwrap());
    let batch = logger.take().unwrap();
    assert!(matches!(batch.signal(), trace::Signal::Logs));
    assert_eq!((batch.records(), logger.pending()), (2, 0));
    assert_eq!(logger.counts().unwrap().ended, 2);
}

#[test]
fn what_was_counted_is_taken_as_metrics() {
    let redactor = redact::Redactor::new(&rules()).unwrap();
    let cumulative = trace::Temporality::Cumulative;
    let meter = trace::Meter::new(&service(), cumulative, &redactor, at(0)).unwrap();
    let counter = meter.counter("sent", "", "");
    counter.add(1, &[]).unwrap();
    let batch = meter.take(&collector(), at(1)).unwrap().unwrap();
    assert!(matches!(batch.signal(), trace::Signal::Metrics));
}

#[test]
fn an_export_the_collector_refuses_says_what_was_lost() {
    let tracer = tracer();
    let batch = exported(&tracer);
    let refused = trace::Response {
        status: 400,
        headers: Vec::new(),
        body: Vec::new(),
    };
    let failure = tracer.settle(batch.records(), Ok(&refused)).unwrap_err();
    let trace::ExportRefusal::Refused(lost) = failure.kind else {
        panic!("{failure:?} is no refusal of the collector's");
    };
    assert_eq!(
        (lost.records, lost.status, lost.may_pass),
        (1, Some(400), false)
    );
    let batch = exported(&tracer);
    let failure = tracer.settle(batch.records(), Err(&trace::Unanswered::TimedOut));
    assert!(matches!(
        failure.unwrap_err().kind,
        trace::ExportRefusal::Unanswered(lost) if lost.may_pass
    ));
    let counts = tracer.counts().unwrap();
    assert_eq!((counts.ended, counts.failed), (2, 2));
}

#[test]
fn a_context_is_carried_on() {
    let context = trace::Handed {
        traceparent: "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01".to_owned(),
        tracestate: "a=1".to_owned(),
        remote: true,
    };
    let headers = trace::carried(&context).unwrap();
    let read = trace::received(&headers).unwrap().unwrap();
    assert_eq!(read.traceparent, context.traceparent);
    let again = tracer().carried_on(&headers).unwrap().unwrap();
    assert_eq!(again.span_id, "b7ad6b7169203331");
}

#[test]
fn a_time_past_every_instant_is_refused_and_nothing_is_begun_or_taken() {
    let past = at(253_402_207_201_000);
    let tracer = tracer();
    let begun = trace::Begun {
        name: "work".to_owned(),
        kind: trace::SpanKind::Internal,
        parent: None,
    };
    let refused = tracer.begin(&begun, &[1; 24], past).unwrap_err();
    assert!(matches!(refused.kind, trace::Refusal::Request));
    let refused = tracer.due(past).unwrap_err();
    assert!(matches!(refused.kind, trace::Refusal::Request));
    let redactor = redact::Redactor::new(&rules()).unwrap();
    let cumulative = trace::Temporality::Cumulative;
    trace::Meter::new(&service(), cumulative, &redactor, past).unwrap_err();
    let meter = trace::Meter::new(&service(), cumulative, &redactor, at(0)).unwrap();
    meter.counter("sent", "", "").add(1, &[]).unwrap();
    meter.take(&collector(), past).unwrap_err();
    meter.prometheus(past).unwrap_err();
    assert!(meter.take(&collector(), at(1)).unwrap().is_some());
    let logger = trace::Logger::new(&service(), &collector(), &redactor).unwrap();
    logger.due(past).unwrap_err();
}

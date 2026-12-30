use std::time::Duration;

use lunarlight_http::trace_context::TRACEPARENT;
use lunarlight_http::{Headers, Method, UnansweredKind};
use lunarlight_testkit::{FakeRandom, ScriptedHttp, answered};

use super::*;
use crate::testing::{COLLECTOR, at, guarded, sent, spans, started, tracer, tracing};

/// Ends a span named `name` on `tracer`.
fn ended(tracer: &Tracer, name: &str) {
    tracer.begin(name, Kind::Internal, None).unwrap().end();
}

/// A collector's answer of `status` with `body`.
fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

#[test]
fn a_span_that_ends_with_the_queue_full_is_dropped_and_counted() {
    let (tracer, _) = started(
        tracing().limits(Limits::new().records(1)),
        FakeRandom::seeded(3),
    );
    ended(&tracer, "kept");
    ended(&tracer, "dropped");
    assert_eq!(tracer.pending(), 1);
    let counts = tracer.counts();
    assert_eq!((counts.ended, counts.dropped), (1, 1));
}

/// What a span of [`ended`] of a name of one letter counts for.
const ONE: usize = 257;

#[test]
fn a_span_that_does_not_fit_the_bytes_left_is_dropped_alone_until_what_is_held_is_taken() {
    let limits = Limits::new().batch(1).bytes(2 * ONE);
    let (tracer, _) = started(tracing().limits(limits), FakeRandom::seeded(3));
    ended(&tracer, "a");
    ended(&tracer, "bc");
    ended(&tracer, "d");
    ended(&tracer, "e");
    let counts = tracer.counts();
    assert_eq!((counts.ended, counts.dropped, tracer.pending()), (2, 2, 2));
    // The one taken gives its bytes back, and no more than its own.
    let taken = tracer.take().unwrap();
    assert_eq!(spans(&taken)[0]["name"], "a");
    ended(&tracer, "fg");
    ended(&tracer, "h");
    let counts = tracer.counts();
    assert_eq!((counts.ended, counts.dropped), (3, 3));
}

#[test]
fn what_is_held_is_due_once_it_takes_half_of_the_bytes() {
    let due = |bytes: usize| {
        let limits = Limits::new().bytes(bytes);
        let (tracer, _) = started(tracing().limits(limits), FakeRandom::seeded(3));
        assert!(!tracer.due(), "nothing is held");
        ended(&tracer, "a");
        assert_eq!(tracer.pending(), 1);
        tracer.due()
    };
    assert!(due(2 * ONE));
    assert!(due(2 * ONE - 1));
    assert!(!due(2 * ONE + 1));
    let none = Limits::new().bytes(0);
    let (tracer, _) = started(tracing().limits(none), FakeRandom::seeded(3));
    ended(&tracer, "a");
    assert!(!tracer.due(), "nothing is held where nothing may be");
}

#[test]
fn a_span_with_no_random_bytes_is_not_begun_and_is_counted() {
    let (tracer, _) = started(tracing(), FakeRandom::of([1; 20]));
    assert!(tracer.begin("root", Kind::Internal, None).is_none());
    let (child_less, _) = started(tracing(), FakeRandom::of([1; 16]));
    let parent = SpanContext::new(
        TraceId::from_bytes([1; 16]).unwrap(),
        SpanId::from_bytes([1; 8]).unwrap(),
        true,
    );
    assert!(
        child_less
            .begin("child", Kind::Internal, Some(&parent))
            .is_some()
    );
    assert!(
        child_less
            .begin("child", Kind::Internal, Some(&parent))
            .is_some()
    );
    assert!(
        child_less
            .begin("child", Kind::Internal, Some(&parent))
            .is_none()
    );
    assert_eq!(tracer.counts().undrawn, 1);
    assert_eq!(child_less.counts().undrawn, 1);
}

#[test]
fn what_is_held_is_due_once_a_batch_is_whole_or_its_oldest_has_waited() {
    let limits = Limits::new().batch(2).wait(Duration::from_secs(5));
    let (tracer, clock) = started(tracing().limits(limits), FakeRandom::seeded(4));
    assert!(!tracer.due());
    ended(&tracer, "first");
    assert!(!tracer.due());
    clock.set(at(5));
    assert!(tracer.due());
    clock.set(at(0));
    ended(&tracer, "second");
    assert!(tracer.due());
}

#[test]
fn what_is_held_is_taken_a_batch_at_a_time_as_the_request_that_sends_it() {
    let tracing = guarded().limits(Limits::new().batch(2));
    let (tracer, _) = started(tracing, FakeRandom::seeded(5));
    assert!(tracer.take().is_none());
    for name in ["a", "b", "c"] {
        ended(&tracer, name);
    }
    let first = tracer.take().unwrap();
    assert_eq!((first.signal(), first.records()), (Signal::Traces, 2));
    let request = first.request();
    assert_eq!(request.method, Method::Post);
    assert_eq!(&*request.url.expose(), COLLECTOR);
    let headers: Vec<(String, String)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().to_string()))
        .collect();
    assert_eq!(
        headers,
        [
            ("content-type".to_owned(), "application/json".to_owned()),
            ("authorization".to_owned(), "Bearer hunter2".to_owned()),
        ]
    );
    assert_eq!(request.most, Some(64 << 10));
    assert_eq!(
        sent(&first)["resourceSpans"][0]["scopeSpans"][0]["spans"][1]["name"],
        "b"
    );
    assert!(!format!("{first:?}").contains("hunter2"));
    assert_eq!(tracer.take().unwrap().into_request().method, Method::Post);
    assert_eq!(tracer.pending(), 0);
}

#[test]
fn a_flush_sends_what_was_held_and_counts_what_the_collector_took() {
    let (tracer, _) = started(
        tracing().limits(Limits::new().batch(2)),
        FakeRandom::seeded(6),
    );
    for name in ["a", "b", "c", "d", "e"] {
        ended(&tracer, name);
    }
    let http = ScriptedHttp::default()
        .answering(Method::Post, COLLECTOR, answer(200, "{}"))
        .answering(
            Method::Post,
            COLLECTOR,
            answer(200, r#"{"partialSuccess":{"rejectedSpans":"1"}}"#),
        )
        .answering(
            Method::Post,
            COLLECTOR,
            answer(200, r#"{"partialSuccess":{"rejectedSpans":1}}"#),
        );
    assert_eq!(answered(tracer.flush(&http)).unwrap(), Ok(3));
    http.finish().unwrap();
    let counts = tracer.counts();
    assert_eq!((counts.ended, counts.sent, counts.rejected), (5, 3, 2));
    let empty = ScriptedHttp::default();
    assert_eq!(answered(tracer.flush(&empty)).unwrap(), Ok(0));
    empty.finish().unwrap();
}

#[test]
fn a_flush_stops_at_the_first_batch_that_failed_and_leaves_the_rest() {
    let (tracer, _) = started(
        tracing().limits(Limits::new().batch(1)),
        FakeRandom::seeded(7),
    );
    ended(&tracer, "a");
    ended(&tracer, "b");
    let http = ScriptedHttp::default().failing(Method::Post, COLLECTOR, UnansweredKind::TimedOut);
    let failed = answered(tracer.flush(&http)).unwrap().unwrap_err();
    http.finish().unwrap();
    assert_eq!(
        failed,
        ExportError::Unanswered {
            signal: Signal::Traces,
            unanswered: UnansweredKind::TimedOut,
            records: 1
        }
    );
    assert_eq!(tracer.pending(), 1);
    let http = ScriptedHttp::default().answering(Method::Post, COLLECTOR, answer(401, "no"));
    let refused = answered(tracer.flush(&http)).unwrap().unwrap_err();
    http.finish().unwrap();
    assert_eq!(
        refused,
        ExportError::Refused {
            signal: Signal::Traces,
            status: 401,
            records: 1
        }
    );
    assert_eq!(tracer.counts().failed, 2);
}

#[test]
fn a_tracer_and_its_tracing_show_no_credential() {
    let tracing = guarded()
        .resource("deployment.environment", "test")
        .restarting();
    let shown = format!("{tracing:?}");
    assert!(shown.starts_with(
        r#"Tracing { service: "notes", endpoint: Endpoint { encoding: Json, host: "collector.example", .. }"#
    ));
    assert!(shown.contains("continuing: false"));
    assert!(!shown.contains("hunter2"));
    let (tracer, _) = tracer();
    ended(&tracer, "a");
    assert!(format!("{tracer:?}").contains("pending: 1"));
}

#[test]
fn a_send_cut_before_the_collector_answered_counts_its_spans_as_failed() {
    let (tracer, _) = started(
        tracing().limits(Limits::new().batch(2)),
        FakeRandom::seeded(8),
    );
    for name in ["a", "b", "c"] {
        ended(&tracer, name);
    }
    let http = ScriptedHttp::default().silent(Method::Post, COLLECTOR);
    let mut flushing = Box::pin(tracer.flush(&http));
    assert!(lunarlight_testkit::poll_once(flushing.as_mut()).is_pending());
    drop(flushing);
    http.finish().unwrap();
    let counts = tracer.counts();
    assert_eq!((counts.failed, counts.sent), (2, 0));
    assert_eq!(tracer.pending(), 1);
}

#[test]
fn a_request_s_trace_is_carried_on_unless_the_tracer_restarts_every_trace() {
    let parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let headers = [(TRACEPARENT, parent.as_bytes())];
    let (continuing, _) = tracer();
    let carried = continuing.carried_on(headers).unwrap();
    assert_eq!(carried.traceparent(), parent);
    let (restarting, _) = started(tracing().restarting(), FakeRandom::seeded(9));
    assert_eq!(restarting.carried_on(headers), None);
}

#[test]
fn spans_are_written_under_the_scope_the_tracing_names() {
    let scope = Scope::new("acme-notes").version("1.2.0");
    let (tracer, _) = started(tracing().scope(scope), FakeRandom::seeded(10));
    ended(&tracer, "a");
    let export = tracer.take().unwrap();
    assert_eq!(
        sent(&export)["resourceSpans"][0]["scopeSpans"][0]["scope"],
        serde_json::json!({ "name": "acme-notes", "version": "1.2.0" })
    );
}

/// A collector that takes every span, and whose answer comes after the
/// tracer ended one more.
struct Busy(Tracer);

impl lunarlight_http::Http for Busy {
    fn send(
        &self,
        _: lunarlight_http::Request,
    ) -> impl Future<Output = Result<Response, lunarlight_http::HttpError>> + Send {
        ended(&self.0, "meanwhile");
        std::future::ready(Ok(answer(200, "{}")))
    }
}

#[test]
fn a_flush_sends_what_was_held_as_it_began_and_leaves_what_ended_since() {
    let (tracer, _) = started(
        tracing().limits(Limits::new().batch(2)),
        FakeRandom::seeded(11),
    );
    for name in ["a", "b"] {
        ended(&tracer, name);
    }
    let busy = Busy(tracer.clone());
    assert_eq!(answered(tracer.flush(&busy)).unwrap(), Ok(2));
    assert_eq!(tracer.pending(), 1);
    // A settled export counts as many as the collector took.
    ended(&tracer, "c");
    let export = tracer.take().unwrap();
    assert_eq!(
        tracer.settle(export.records(), &Ok(answer(200, "{}"))),
        Ok(2)
    );
}

use lunarlight_http::{Headers, Method, Response};
use lunarlight_redact::Redactor;
use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock, answered};
use lunarlight_trace::{Endpoint, Kind, Limits, Logging, Severity};

use super::*;
use crate::testing::{COLLECTOR, at, started, tracing};

/// A collector that takes `sends` sends, each answered `200`.
fn collector(sends: usize) -> Arc<ScriptedHttp> {
    let took = || Response::new(200, Headers::new(), "{}");
    let script = (0..sends).fold(ScriptedHttp::default(), |script, _| {
        script.answering(Method::Post, COLLECTOR, took())
    });
    Arc::new(script)
}

/// A tracer that sends a batch of two spans, holding `held` that ended.
fn holding(held: usize) -> Tracer {
    let limits = Limits::new().batch(2);
    let (tracer, _) = started(tracing().limits(limits), FakeRandom::seeded(11));
    for _ in 0..held {
        tracer.begin("job", Kind::Internal, None).unwrap().end();
    }
    tracer
}

#[test]
fn a_host_that_may_stop_sends_all_that_is_held() {
    let tracer = holding(3);
    let http = collector(2);
    let sending = Sending::new(tracer.clone(), Arc::clone(&http));
    answered(sending.after(Then::Stops).unwrap()).unwrap();
    http.finish().unwrap();
    assert_eq!((tracer.pending(), tracer.counts().sent), (0, 3));
    assert!(sending.after(Then::Stops).is_none());
}

#[test]
fn a_host_that_goes_on_sends_what_is_due_alone() {
    let tracer = holding(1);
    let http = collector(1);
    let sending = Sending::new(tracer.clone(), Arc::clone(&http));
    assert!(sending.after(Then::Runs).is_none());
    tracer.begin("job", Kind::Internal, None).unwrap().end();
    answered(sending.after(Then::Runs).unwrap()).unwrap();
    http.finish().unwrap();
    assert_eq!((tracer.pending(), tracer.counts().sent), (0, 2));
}

#[test]
fn one_send_is_under_way_at_a_time_where_the_host_goes_on() {
    let tracer = holding(2);
    let http = collector(1);
    let sending = Sending::new(tracer.clone(), Arc::clone(&http));
    let cut = sending.after(Then::Runs).unwrap();
    assert!(sending.after(Then::Runs).is_none());
    let stopping = sending.after(Then::Stops).unwrap();
    drop((cut, stopping));
    answered(sending.after(Then::Runs).unwrap()).unwrap();
    http.finish().unwrap();
    assert_eq!(tracer.counts().sent, 2);
}

#[test]
fn a_send_the_collector_refused_is_counted_and_lets_the_next_go() {
    let tracer = holding(2);
    let refused = Response::new(503, Headers::new(), "");
    let http = Arc::new(ScriptedHttp::default().answering(Method::Post, COLLECTOR, refused));
    let sending = Sending::new(tracer.clone(), Arc::clone(&http));
    answered(sending.after(Then::Runs).unwrap()).unwrap();
    http.finish().unwrap();
    assert_eq!(tracer.counts().failed, 2);
    tracer.begin("job", Kind::Internal, None).unwrap().end();
    tracer.begin("job", Kind::Internal, None).unwrap().end();
    assert!(sending.after(Then::Runs).is_some());
}

#[test]
fn a_logger_s_records_are_sent_as_a_tracer_s_spans_are() {
    let redactor = Redactor::builder().build().unwrap();
    let logger = Logging::new("notes", Endpoint::json(COLLECTOR), redactor)
        .limits(Limits::new().batch(2))
        .start(StoppedClock::at(at(0)));
    let http = collector(2);
    let sending = Sending::new(logger.clone(), Arc::clone(&http));
    let write = || logger.emit(Severity::Info, "told", [("a", 1)], None);
    assert!(sending.after(Then::Stops).is_none());
    write();
    assert!(sending.after(Then::Runs).is_none());
    write();
    answered(sending.after(Then::Runs).unwrap()).unwrap();
    assert_eq!((logger.pending(), logger.counts().sent), (0, 2));
    write();
    answered(sending.after(Then::Stops).unwrap()).unwrap();
    http.finish().unwrap();
    assert_eq!((logger.pending(), logger.counts().sent), (0, 3));
}

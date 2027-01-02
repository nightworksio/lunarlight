use lunarlight_http::trace_context::{TRACEPARENT, TRACESTATE, TraceState, read_traceparent};
use lunarlight_http::{Headers, Method};
use lunarlight_secret::SecretText;
use lunarlight_testkit::{ScriptedHttp, answered};

use super::*;

const PARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
const THERE: &str = "https://api.example/notes";

fn context() -> SpanContext {
    read_traceparent(PARENT)
        .unwrap()
        .with_state(TraceState::read(["vendor=a"]).unwrap())
}

#[test]
fn every_request_carries_the_trace_on_in_place_of_what_it_carried() {
    let took = || Response::new(200, Headers::new(), "");
    let http = ScriptedHttp::default()
        .answering(Method::Get, THERE, took())
        .answering(Method::Get, THERE, took());
    let carrying = Carrying::new(&http, Some(&context()));
    assert_eq!(carrying.context(), Some(&context()));
    let stale = Request::new(Method::Get, SecretText::plain(THERE))
        .header(TRACEPARENT, SecretText::plain("00-stale"));
    answered(carrying.send(stale)).unwrap().unwrap();
    let plain = Carrying::new(&http, None);
    assert!(plain.context().is_none());
    answered(plain.send(Request::new(Method::Get, SecretText::plain(THERE))))
        .unwrap()
        .unwrap();
    http.finish().unwrap();
    let sent = http.sent();
    let said = |at: usize, name: &str| {
        sent[at]
            .headers
            .get(name)
            .map(|value| value.expose().to_string())
    };
    assert_eq!(said(0, TRACEPARENT).as_deref(), Some(PARENT));
    assert_eq!(said(0, TRACESTATE).as_deref(), Some("vendor=a"));
    assert_eq!(sent[0].headers.all(TRACEPARENT).count(), 1);
    assert_eq!(said(1, TRACEPARENT), None);
    assert!(format!("{carrying:?}").starts_with("Carrying { context: Some(SpanContext {"));
}

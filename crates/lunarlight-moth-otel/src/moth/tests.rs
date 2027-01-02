use std::sync::Arc;
use std::time::Duration;

use http::{Method, Request, StatusCode};
use lunarlight_testkit::{FakeRandom, ScriptedHttp, answered};
use serde_json::{Value as Json, json};

use lunarlight_http::trace_context::TRACEPARENT;

use super::*;
use crate::AppOtel;
use crate::testing::{spans, started, tracer, tracing};

/// A trace's parent as W3C Trace Context's example writes it.
const PARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

/// A handler that begins a span of its own under its request's, and
/// answers with its request's trace id.
async fn read(trace: Trace) -> String {
    if let Some(mut span) = trace.span("read", Kind::Internal) {
        span.set("note.id", "7");
        span.end();
    }
    trace
        .context()
        .map_or_else(String::new, |context| context.trace_id().to_string())
}

async fn broken() -> StatusCode {
    StatusCode::BAD_GATEWAY
}

/// The network the tests' own services call from.
const OWN: &str = "10.0.0.0/8";

/// What `tracer` watches an application through, trusting nobody.
fn watched(tracer: &Tracer) -> Watched {
    Watched {
        tracer: tracer.clone(),
        trusted: Vec::new(),
    }
}

/// An application traced by `tracer`, its spans sent to `collector`,
/// carrying on the traces of the tests' own services.
fn app(tracer: &Tracer, collector: &Arc<ScriptedHttp>) -> App<()> {
    let own = [OWN.parse::<Range>().unwrap()];
    App::new(())
        .traced_trusting(tracer, Arc::clone(collector), &own)
        .get("/notes/{id}", read)
        .unwrap()
        .get("/broken", broken)
        .unwrap()
        .route(Method::from_bytes(b"BREW").unwrap(), "/pot", read)
        .unwrap()
}

/// A request of `method` to `uri`, with the header `traceparent` where it
/// is given one.
fn request(method: &str, uri: &str, parent: Option<&str>) -> Request<Vec<u8>> {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(parent) = parent {
        request = request.header(TRACEPARENT, parent);
    }
    request.body(Vec::new()).unwrap()
}

/// The same, from the client at `address`.
fn from(address: &str, request: Request<Vec<u8>>) -> Request<Vec<u8>> {
    let mut request = request;
    let peer = Peer::new(address.parse().unwrap());
    request.extensions_mut().insert(peer);
    request
}

/// The attribute `key` of `span`.
fn attribute<'s>(span: &'s Json, key: &str) -> &'s Json {
    span["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|attribute| attribute["key"] == key)
        .map_or(&Json::Null, |attribute| &attribute["value"])
}

#[test]
fn a_request_is_a_server_span_of_its_route_carrying_on_its_trace() {
    let (tracer, _) = tracer();
    let collector = Arc::new(ScriptedHttp::default());
    let app = app(&tracer, &collector);
    let own = from("10.1.2.3", request("GET", "/notes/7", Some(PARENT)));
    let response = answered(app.answer(own)).unwrap();
    assert_eq!(response.body(), b"4bf92f3577b34da6a3ce929d0e0e4736");
    let export = tracer.take().unwrap();
    let sent = spans(&export);
    let (child, served) = (&sent[0], &sent[1]);
    assert_eq!(served["name"], "GET /notes/{id}");
    assert_eq!(served["kind"], 2);
    assert_eq!(served["parentSpanId"], "00f067aa0ba902b7");
    assert_eq!(served["flags"], 0x301);
    assert_eq!(
        attribute(served, "http.request.method"),
        &json!({ "stringValue": "GET" })
    );
    assert_eq!(
        attribute(served, "http.route"),
        &json!({ "stringValue": "/notes/{id}" })
    );
    assert_eq!(
        attribute(served, "http.response.status_code"),
        &json!({ "intValue": "200" })
    );
    assert_eq!(
        attribute(served, "moth.request.id"),
        &json!({ "stringValue": "1" })
    );
    assert_eq!(served.get("status"), None);
    assert_eq!(child["name"], "read");
    assert_eq!(child["parentSpanId"], served["spanId"]);
    assert_eq!(child["traceId"], served["traceId"]);
    collector.finish().unwrap();
}

#[test]
fn a_request_no_route_answers_is_named_by_its_method_and_a_fault_is_an_error() {
    let (tracer, _) = tracer();
    let collector = Arc::new(ScriptedHttp::default());
    let app = app(&tracer, &collector);
    answered(app.answer(request("GET", "/nowhere/secret-token", None))).unwrap();
    answered(app.answer(request("GET", "/broken", None))).unwrap();
    answered(app.answer(request("BREW", "/pot", None))).unwrap();
    let export = tracer.take().unwrap();
    assert!(!String::from_utf8_lossy(&export.request().body).contains("secret-token"));
    let sent = spans(&export);
    assert_eq!(sent[0]["name"], "GET");
    assert_eq!(sent[0].get("parentSpanId"), None);
    assert_eq!(attribute(&sent[0], "http.route"), &Json::Null);
    assert_eq!(
        attribute(&sent[0], "http.response.status_code"),
        &json!({ "intValue": "404" })
    );
    assert_eq!(sent[1]["name"], "GET /broken");
    assert_eq!(sent[1]["status"], json!({ "code": 2 }));
    assert_eq!(
        attribute(&sent[1], "error.type"),
        &json!({ "stringValue": "502" })
    );
    let brewed: Vec<&Json> = sent
        .iter()
        .filter(|span| span["name"] == "HTTP /pot")
        .collect();
    assert_eq!(
        attribute(brewed[0], "http.request.method"),
        &json!({ "stringValue": "_OTHER" })
    );
    assert_eq!(
        attribute(brewed[0], "http.request.method_original"),
        &json!({ "stringValue": "BREW" })
    );
    collector.finish().unwrap();
}

#[test]
fn a_restarting_tracer_begins_a_trace_of_its_own_for_every_request() {
    let collector = Arc::new(ScriptedHttp::default());
    let (tracer, _) = started(tracing().restarting(), FakeRandom::seeded(9));
    let own = [OWN.parse::<Range>().unwrap()];
    let app = App::new(())
        .traced_trusting(&tracer, Arc::clone(&collector), &own)
        .get("/", read)
        .unwrap();
    let asked = from("10.1.2.3", request("GET", "/", Some(PARENT)));
    let response = answered(app.answer(asked)).unwrap();
    assert_ne!(response.body(), b"4bf92f3577b34da6a3ce929d0e0e4736");
    let sent = spans(&tracer.take().unwrap());
    assert_eq!(sent[1].get("parentSpanId"), None);
    collector.finish().unwrap();
}

#[test]
fn a_request_begins_a_trace_of_its_own_unless_its_client_is_trusted() {
    let parent_of = |app: &App<()>, tracer: &Tracer, request: Request<Vec<u8>>| {
        let response = answered(app.answer(request)).unwrap();
        let carried = response.body() == b"4bf92f3577b34da6a3ce929d0e0e4736";
        let sent = spans(&tracer.take().unwrap());
        let parent = sent[1].get("parentSpanId").cloned();
        assert_eq!(carried, parent.is_some());
        parent
    };
    let (tracer, _) = tracer();
    let collector = Arc::new(ScriptedHttp::default());
    let trusting = app(&tracer, &collector);
    let asked = || request("GET", "/notes/7", Some(PARENT));
    let parent = Some(json!("00f067aa0ba902b7"));
    assert_eq!(
        parent_of(&trusting, &tracer, from("10.9.9.9", asked())),
        parent
    );
    assert_eq!(
        parent_of(&trusting, &tracer, from("192.0.2.1", asked())),
        None
    );
    assert_eq!(parent_of(&trusting, &tracer, asked()), None);
    let anyone = App::new(())
        .traced(&tracer, Arc::clone(&collector))
        .get("/notes/{id}", read)
        .unwrap();
    assert_eq!(parent_of(&anyone, &tracer, from("10.9.9.9", asked())), None);
    collector.finish().unwrap();
}

#[test]
fn a_request_traced_by_none_carries_an_empty_trace() {
    let collector = Arc::new(ScriptedHttp::default());
    let app = App::new(()).get("/", read).unwrap();
    assert_eq!(
        answered(app.answer(request("GET", "/", None)))
            .unwrap()
            .body(),
        b""
    );
    let (tracer, _) = started(tracing(), FakeRandom::of([]));
    let app = App::new(())
        .traced(&tracer, Arc::clone(&collector))
        .get("/", read)
        .unwrap();
    assert_eq!(
        answered(app.answer(request("GET", "/", None)))
            .unwrap()
            .body(),
        b""
    );
    assert_eq!(tracer.counts().undrawn, 1);
    assert_eq!(format!("{:?}", Trace::default()), "Trace(None)");
    collector.finish().unwrap();
}

#[test]
fn a_job_is_an_internal_span_of_its_own_trace_and_an_error_where_it_failed() {
    let (tracer, clock) = tracer();
    let due = SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_238_807);
    let ran = watched(&tracer).job("sweep", due).unwrap();
    let context = ran.context().unwrap();
    clock.set(crate::testing::at(1));
    ran.ended(&Ended::Ran);
    let failed = watched(&tracer).job("report", due).unwrap();
    let fault = std::io::Error::other("the job `report` failed");
    failed.ended(&Ended::Failed { fault: &fault });
    let sent = spans(&tracer.take().unwrap());
    assert_eq!(sent[0]["name"], "sweep");
    assert_eq!(sent[0]["traceId"], context.trace_id().to_string());
    assert_eq!(sent[0]["spanId"], context.span_id().to_string());
    assert_eq!(sent[0]["kind"], 1);
    assert_eq!(
        attribute(&sent[0], "moth.job.name"),
        &json!({ "stringValue": "sweep" })
    );
    assert_eq!(
        attribute(&sent[0], "moth.job.due"),
        &json!({ "intValue": "1797238807" })
    );
    assert_eq!(sent[0].get("status"), None);
    assert_eq!(
        sent[1]["status"],
        json!({ "message": "the job `report` failed", "code": 2 })
    );
    let early = watched(&tracer)
        .job("early", SystemTime::UNIX_EPOCH - Duration::from_secs(1))
        .unwrap();
    early.ended(&Ended::Ran);
    let sent = spans(&tracer.take().unwrap());
    assert_eq!(
        attribute(&sent[0], "moth.job.due"),
        &json!({ "intValue": "0" })
    );
}

#[test]
fn a_trace_shows_its_context() {
    let collector = Arc::new(ScriptedHttp::default());
    let (tracer, _) = tracer();
    let app = App::new(())
        .traced(&tracer, Arc::clone(&collector))
        .get("/", |trace: Trace| async move { format!("{trace:?}") })
        .unwrap();
    let shown = answered(app.answer(request("GET", "/", None))).unwrap();
    assert!(String::from_utf8_lossy(shown.body()).starts_with("Trace(Some(SpanContext {"));
    collector.finish().unwrap();
}

#[test]
fn a_request_s_watch_ended_with_no_answer_ends_its_span_named_by_its_method_alone() {
    let (tracer, _clock) = tracer();
    let (mut parts, ()) = Request::get("/notes/7").body(()).unwrap().into_parts();
    let watching = watched(&tracer).request(&mut parts, None).unwrap();
    watching.ended(&Ended::Ran);
    let sent = spans(&tracer.take().unwrap());
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["name"], "GET");
    assert_eq!(sent[0]["kind"], 2);
    assert_eq!(sent[0].get("status"), None);
    let keys: Vec<&str> = sent[0]["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|attribute| attribute["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["http.request.method"]);
}

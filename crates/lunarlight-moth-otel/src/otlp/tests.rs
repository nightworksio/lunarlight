use lunarlight_testkit::FakeRandom;

use crate::context::read_traceparent;
use crate::span::Kind;
use crate::testing::{started, tracing};

#[test]
fn spans_are_written_as_one_export_of_one_resource_and_scope() {
    let random = FakeRandom::of([[1; 16].as_slice(), &[2; 8], &[3; 8], &[4; 8]].concat());
    let (tracer, _) = started(tracing().resource("deployment.environment", "test"), random);
    let parent = read_traceparent("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01")
        .unwrap()
        .with_state(crate::TraceState::read(["congo=\"t61\""]).unwrap());
    let root = tracer.begin("root", Kind::Internal, None).unwrap();
    let mut child = tracer
        .begin("child", Kind::Client, Some(root.context()))
        .unwrap();
    child.set("flag", true);
    child.set("weight", 0.25);
    child.set("ratio", f64::NAN);
    child.status(crate::Status::Error(String::new()));
    let mut served = tracer.begin("served", Kind::Server, Some(&parent)).unwrap();
    served.status(crate::Status::Error("broke".to_owned()));
    child.end();
    root.end();
    served.end();
    let body = String::from_utf8(tracer.take().unwrap().request().body.clone()).unwrap();
    let root_trace = "01".repeat(16);
    let expected = [
        r#"{"resourceSpans":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"notes"}},{"key":"deployment.environment","value":{"stringValue":"test"}}]},"scopeSpans":[{"scope":{"name":"lunarlight-moth-otel"},"spans":["#,
        &format!(r#"{{"traceId":"{root_trace}","spanId":"0303030303030303","parentSpanId":"0202020202020202","flags":257,"name":"child","kind":3,"startTimeUnixNano":"1797238800000000000","endTimeUnixNano":"1797238800000000000","attributes":[{{"key":"flag","value":{{"boolValue":true}}}},{{"key":"weight","value":{{"doubleValue":0.25}}}},{{"key":"ratio","value":{{"doubleValue":"NaN"}}}}],"status":{{"code":2}}}},"#),
        &format!(r#"{{"traceId":"{root_trace}","spanId":"0202020202020202","flags":257,"name":"root","kind":1,"startTimeUnixNano":"1797238800000000000","endTimeUnixNano":"1797238800000000000"}},"#),
        r#"{"traceId":"4bf92f3577b34da6a3ce929d0e0e4736","spanId":"0404040404040404","traceState":"congo=\"t61\"","parentSpanId":"00f067aa0ba902b7","flags":769,"name":"served","kind":2,"startTimeUnixNano":"1797238800000000000","endTimeUnixNano":"1797238800000000000","status":{"message":"broke","code":2}}"#,
        "]}]}]}",
    ]
    .concat();
    assert_eq!(body, expected);
}

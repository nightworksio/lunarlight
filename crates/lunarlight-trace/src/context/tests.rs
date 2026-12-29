use lunarlight_http::{Method, Request};
use lunarlight_said::Says as _;

use super::*;

/// The example of W3C Trace Context, sampled.
const PARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

/// Headers of each name and value of `pairs`, in their order, as a server
/// hands them over.
fn headers<'p>(pairs: &[(&'p str, &'p str)]) -> Vec<(&'p str, &'p [u8])> {
    pairs
        .iter()
        .map(|(name, value)| (*name, value.as_bytes()))
        .collect()
}

#[test]
fn a_traceparent_is_read_as_a_remote_context_and_written_back() {
    let context = read_traceparent(PARENT).unwrap();
    assert_eq!(
        context.trace_id().to_string(),
        "4bf92f3577b34da6a3ce929d0e0e4736"
    );
    assert_eq!(context.span_id().to_string(), "00f067aa0ba902b7");
    assert!(context.is_sampled() && context.is_remote());
    assert!(context.state().is_empty());
    assert_eq!(context.traceparent(), PARENT);
    let unsampled = read_traceparent(&PARENT.replace("-01", "-02")).unwrap();
    assert!(!unsampled.is_sampled());
    assert!(unsampled.traceparent().ends_with("-00"));
    assert!(
        read_traceparent(&PARENT.replace("-01", "-ff"))
            .unwrap()
            .is_sampled()
    );
    assert_eq!(read_traceparent(&format!(" {PARENT}\t")), Ok(context));
}

#[test]
fn a_later_version_is_read_as_far_as_the_first_is() {
    let later = PARENT.replacen("00", "01", 1);
    assert!(read_traceparent(&later).is_ok());
    assert!(read_traceparent(&format!("{later}-what-comes-later")).is_ok());
    assert_eq!(
        read_traceparent(&format!("{later}what")),
        Err(TraceparentError::Malformed)
    );
}

#[test]
fn a_traceparent_that_is_none_is_refused_by_its_kind() {
    let refused: [(&str, TraceparentError); 10] = [
        ("", TraceparentError::Malformed),
        (&PARENT[..54], TraceparentError::Malformed),
        (&PARENT.replace('-', "_"), TraceparentError::Malformed),
        (&PARENT.to_uppercase(), TraceparentError::Malformed),
        (&PARENT.replacen("00", "0g", 1), TraceparentError::Malformed),
        (&PARENT.replace("4bf9", "4bfé"), TraceparentError::Malformed),
        (
            &PARENT.replacen("00", "ff", 1),
            TraceparentError::ForbiddenVersion,
        ),
        (&format!("{PARENT}-00"), TraceparentError::Trailing),
        (
            &PARENT.replace("4bf92f3577b34da6a3ce929d0e0e4736", &"0".repeat(32)),
            TraceparentError::ZeroTraceId,
        ),
        (
            &PARENT.replace("00f067aa0ba902b7", &"0".repeat(16)),
            TraceparentError::ZeroParentId,
        ),
    ];
    for (text, error) in refused {
        assert_eq!(read_traceparent(text), Err(error), "{text}");
        let id = format!("trace.traceparent.{}", error.kind());
        assert_eq!(error.said().id(), id);
        assert_ne!(error.to_string(), "");
    }
    let kinds = [
        TraceparentError::Malformed,
        TraceparentError::ForbiddenVersion,
        TraceparentError::Trailing,
        TraceparentError::ZeroTraceId,
        TraceparentError::ZeroParentId,
    ]
    .map(TraceparentError::kind);
    assert_eq!(
        kinds,
        [
            "malformed",
            "forbidden_version",
            "trailing",
            "zero_trace_id",
            "zero_parent_id"
        ]
    );
}

#[test]
fn a_tracestate_is_read_across_its_headers_and_written_back() {
    let state =
        TraceState::read(["congo=t61rcWkgMzE, ,", "\trojo=00f067aa0ba902b7 ,a@b=c d"]).unwrap();
    let members: Vec<(&str, &str)> = state.members().collect();
    assert_eq!(
        members,
        [
            ("congo", "t61rcWkgMzE"),
            ("rojo", "00f067aa0ba902b7"),
            ("a@b", "c d")
        ]
    );
    assert_eq!(
        state.to_string(),
        "congo=t61rcWkgMzE,rojo=00f067aa0ba902b7,a@b=c d"
    );
    assert_eq!(format!("{state:?}"), r#"["congo", "rojo", "a@b"]"#);
    assert!(TraceState::read([""]).unwrap().is_empty());
    assert_eq!(TraceState::new(), TraceState::default());
}

#[test]
fn a_tracestate_that_is_none_is_refused_by_its_kind() {
    let long_key = format!("a{}", "b".repeat(256));
    let long_tenant = format!("{}@b", "1".repeat(242));
    let long_system = format!("a@{}", "b".repeat(15));
    let long_value = format!("a={}", "v".repeat(257));
    let many: Vec<String> = (0..33).map(|member| format!("k{member}=v")).collect();
    let refused: [(&str, TraceStateError); 12] = [
        ("congo", TraceStateError::Member),
        ("Congo=1", TraceStateError::Key),
        ("1congo=1", TraceStateError::Key),
        ("con.go=1", TraceStateError::Key),
        (&format!("{long_key}=1"), TraceStateError::Key),
        (&format!("{long_tenant}=1"), TraceStateError::Key),
        (&format!("{long_system}=1"), TraceStateError::Key),
        ("a=", TraceStateError::Value),
        ("a=b=c", TraceStateError::Value),
        ("a=b\u{1}", TraceStateError::Value),
        (&long_value, TraceStateError::Value),
        ("a=1,a=2", TraceStateError::Repeated),
    ];
    for (text, error) in refused {
        assert_eq!(TraceState::read([text]), Err(error), "{text}");
        let id = format!("trace.tracestate.{}", error.kind());
        assert_eq!(error.said().id(), id);
        assert_ne!(error.to_string(), "");
    }
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(
        TraceState::read(many[..32].iter().copied())
            .unwrap()
            .members()
            .count(),
        32
    );
    assert_eq!(TraceState::read(many), Err(TraceStateError::TooMany));
    assert!(TraceState::read(["0a@b=1", "a-_*/9=1", &format!("{}@b=1", "1".repeat(241))]).is_ok());
    let kinds = [
        TraceStateError::Member,
        TraceStateError::Key,
        TraceStateError::Value,
        TraceStateError::Repeated,
        TraceStateError::TooMany,
    ]
    .map(TraceStateError::kind);
    assert_eq!(kinds, ["member", "key", "value", "repeated", "too_many"]);
}

#[test]
fn a_request_s_context_is_its_one_traceparent_and_the_state_it_can_read() {
    let received = SpanContext::received(headers(&[
        ("TraceParent", PARENT),
        (TRACESTATE, "congo=t61rcWkgMzE"),
        ("accept", "*/*"),
        ("TRACESTATE", "rojo=1"),
    ]))
    .unwrap();
    assert_eq!(received.state().to_string(), "congo=t61rcWkgMzE,rojo=1");
    assert!(received.is_remote());
    let stateless =
        SpanContext::received(headers(&[(TRACEPARENT, PARENT), (TRACESTATE, "Congo=1")]));
    assert!(stateless.unwrap().state().is_empty());
    let mut opaque = headers(&[(TRACEPARENT, PARENT)]);
    opaque.push((TRACESTATE, b"a=\xff"));
    assert!(SpanContext::received(opaque).unwrap().state().is_empty());
    assert_eq!(SpanContext::received(headers(&[])), None);
    assert_eq!(
        SpanContext::received(headers(&[(TRACEPARENT, PARENT), (TRACEPARENT, PARENT)])),
        None
    );
    assert_eq!(
        SpanContext::received(headers(&[(TRACEPARENT, "00-zz")])),
        None
    );
    let unreadable: [(&str, &[u8]); 1] = [(TRACEPARENT, b"\xff")];
    assert_eq!(SpanContext::received(unreadable), None);
}

#[test]
fn a_context_is_carried_by_a_request_in_place_of_what_it_carried() {
    let context = read_traceparent(PARENT).unwrap();
    let request = Request::new(Method::Get, "https://api.example/".into())
        .header(TRACEPARENT, "00-old".into())
        .header(TRACESTATE, "old=1".into());
    let carried = context.carried_by(request.clone());
    let value = |request: &Request, name: &str| {
        request
            .headers
            .iter()
            .filter(|(named, _)| named.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.expose().to_string())
            .collect::<Vec<String>>()
    };
    assert_eq!(value(&carried, TRACEPARENT), [PARENT]);
    assert_eq!(value(&carried, TRACESTATE), ["old=1"]);
    let state = TraceState::read(["congo=1"]).unwrap();
    let carried = context.with_state(state).carried_by(request);
    assert_eq!(value(&carried, TRACESTATE), ["congo=1"]);
}

#[test]
fn a_context_shows_its_ids_and_its_state_s_keys_alone() {
    let state = TraceState::read(["congo=hunter2"]).unwrap();
    let made = SpanContext::new(
        TraceId::from_bytes([1; 16]).unwrap(),
        SpanId::from_bytes([2; 8]).unwrap(),
        true,
    )
    .with_state(state);
    assert!(!made.is_remote());
    assert_eq!(made.flags(), 1);
    let shown = format!("{made:?}");
    assert_eq!(
        shown,
        r#"SpanContext { trace: TraceId(01010101010101010101010101010101), span: SpanId(0202020202020202), sampled: true, remote: false, state: ["congo"] }"#
    );
}

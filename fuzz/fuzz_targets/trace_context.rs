//! `lunarlight_trace` reads whatever another service sends as a trace's
//! context without stopping the process, and what it reads it writes so
//! that it reads again as the same.
//!
//! Each line is read as a `traceparent`: one that is read is another
//! service's, carries no state, and is written as version `00` with the
//! trace and the span it was read with, which reads as the same context.
//! The lines together are read as the values of `tracestate`: what is read
//! holds no more members than it reads, each key once, is written back and
//! read as itself, and shows no value where it is printed. The lines are
//! read as a request's headers too, each a name, a `:` and a value that
//! need be no text: a context is received only from one `traceparent`, and
//! carried on a request it is received again as itself. The bytes are read
//! as a gRPC answer's message and status, which is how a collector answers
//! an export.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::trace_context::{
    MOST_MEMBERS, TRACEPARENT, TRACESTATE, TraceState, read_traceparent,
};
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use lunarlight_trace::{SpanContext, SpanId, TraceId, grpc};

fuzz_target!(|data: &[u8]| {
    received(data);
    answered(data);
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    for line in text.split('\n') {
        parent(line);
    }
    state(text);
});

/// A `traceparent`.
fn parent(line: &str) {
    let context = match read_traceparent(line) {
        Ok(context) => context,
        Err(refused) => {
            let _ = refused.to_string();
            assert!(!refused.kind().is_empty());
            return;
        }
    };
    assert!(context.is_remote());
    assert!(context.state().is_empty());
    assert_eq!(context.flags(), u8::from(context.is_sampled()));

    let (trace, span) = (context.trace_id(), context.span_id());
    assert_eq!(TraceId::from_hex(&trace.to_string()), Some(trace));
    assert_eq!(TraceId::from_bytes(trace.to_bytes()), Some(trace));
    assert_eq!(SpanId::from_hex(&span.to_string()), Some(span));
    assert_eq!(SpanId::from_bytes(span.to_bytes()), Some(span));

    let written = context.traceparent();
    assert_eq!(
        written,
        format!("00-{trace}-{span}-{:02x}", context.flags())
    );
    // The trace and the span are written as they were read, whatever the
    // version and the flags that came with them.
    let read = line.trim_matches([' ', '\t']);
    assert_eq!(written.get(3..52), read.get(3..52));
    assert_eq!(read_traceparent(&written).as_ref(), Ok(&context));
}

/// The values of `tracestate`, a line each.
fn state(text: &str) {
    let state = match TraceState::read(text.split('\n')) {
        Ok(state) => state,
        Err(refused) => {
            let _ = refused.to_string();
            assert!(!refused.kind().is_empty());
            return;
        }
    };
    let members: Vec<(&str, &str)> = state.members().collect();
    assert!(members.len() <= MOST_MEMBERS);
    assert_eq!(state.is_empty(), members.is_empty());
    let shown = format!("{state:?}");
    for (at, (key, value)) in members.iter().enumerate() {
        let first = members.iter().position(|(other, _)| other == key);
        assert_eq!(first, Some(at), "{key} is there twice");
        assert!(!key.is_empty() && text.contains(key));
        assert!(!value.is_empty() && text.contains(value));
        assert!(!value.contains([',', '=']) && !value.ends_with(' '));
        // A value is another service's to show: one long enough to be told
        // from a key is not printed. One of letters and digits alone is
        // looked for, which nothing printed around a key runs to.
        let told = value.len() >= 12
            && value.bytes().all(|byte| byte.is_ascii_alphanumeric())
            && !members.iter().any(|(key, _)| key.contains(value));
        assert!(!told || !shown.contains(value), "a value is shown");
    }
    let written = state.to_string();
    assert_eq!(TraceState::read([written.as_str()]).as_ref(), Ok(&state));
}

/// The lines as a request's headers: all before the first `:` of a line is
/// a name, where it is text, and all after it a value.
fn received(data: &[u8]) {
    let headers: Vec<(&str, &[u8])> = data
        .split(|byte| *byte == b'\n')
        .filter_map(|line| {
            let colon = line.iter().position(|byte| *byte == b':')?;
            let (name, value) = line.split_at_checked(colon)?;
            Some((std::str::from_utf8(name).ok()?, value.get(1..)?))
        })
        .collect();
    let named = |wanted: &str| {
        headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case(wanted))
            .count()
    };
    let Some(context) = SpanContext::received(headers.iter().copied()) else {
        return;
    };
    assert_eq!(named(TRACEPARENT), 1, "a context of no one traceparent");
    assert!(context.is_remote());
    assert!(context.state().is_empty() || named(TRACESTATE) > 0);

    // Carried on to the next service, it is received there as it is here.
    let url = SecretText::plain("https://service.example/");
    let request = context.carried_by(Request::new(Method::Get, url));
    let carried: Vec<(String, Vec<u8>)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().as_bytes().to_vec()))
        .collect();
    assert_eq!(named_in(&carried, TRACEPARENT), 1);
    assert_eq!(
        named_in(&carried, TRACESTATE),
        usize::from(!context.state().is_empty())
    );
    assert_eq!(SpanContext::received(carried), Some(context));
}

/// How many of `headers` are named `wanted`, in any case.
fn named_in(headers: &[(String, Vec<u8>)], wanted: &str) -> usize {
    headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(wanted))
        .count()
}

/// The bytes as the message a gRPC answer frames, and as its status.
fn answered(data: &[u8]) {
    if let Some(message) = grpc::unframed(data) {
        // A message read is the first the bytes frame, so framed again it
        // is what they begin with.
        let framed = grpc::framed(message);
        assert!(data.starts_with(&framed));
        assert_eq!(grpc::unframed(&framed), Some(message));
    }
    assert_eq!(grpc::status(None), grpc::UNKNOWN);
    if let Ok(text) = std::str::from_utf8(data) {
        let read = grpc::status(Some(text));
        assert_eq!(grpc::status(Some(&read.to_string())), read);
    }
}

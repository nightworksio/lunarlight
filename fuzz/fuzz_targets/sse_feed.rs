//! `lunarlight_sse::Parser` gives the same events, the same reconnection
//! state and the same refusal however a stream is cut into chunks, and
//! never stops the process; and a frame `lunarlight_sse::Frame` writes is
//! read back as the event it was written as, whatever its values hold.
//!
//! The stream, the places it is cut, the limits and the frame's values are
//! all the fuzzer's. The limits are small, so every bound is reached.

#![no_main]

use std::time::Duration;

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_sse::{Event, Frame, Limits, Parser, Reconnect};

#[derive(Debug, Arbitrary)]
struct Input {
    stream: Vec<u8>,
    cuts: Vec<u16>,
    line: u8,
    event: u8,
    held: u8,
    resumed: Option<String>,
    frame: Written,
}

#[derive(Debug, Arbitrary)]
struct Written {
    comment: Option<String>,
    retry: Option<u64>,
    id: Option<String>,
    name: Option<String>,
    data: Option<String>,
}

/// What a stream fed in `chunks` gives: its events, and how it ended.
fn fed(
    limits: Limits,
    resumed: &Reconnect,
    chunks: &[&[u8]],
) -> (Vec<Event>, Option<lunarlight_sse::Error>, Reconnect) {
    let mut parser = Parser::resuming(limits, resumed);
    let mut events = Vec::new();
    for chunk in chunks {
        if let Err(error) = parser.feed(chunk, &mut events) {
            // A parser that refused refuses again, and reads nothing more.
            assert_eq!(parser.feed(b"\n\n", &mut events), Err(error));
            return (events, Some(error), parser.finish());
        }
    }
    (events, None, parser.finish())
}

fuzz_target!(|input: Input| {
    let limits = Limits::default()
        .line(usize::from(input.line))
        .event(usize::from(input.event))
        .held(usize::from(input.held));
    let resumed = input
        .resumed
        .as_deref()
        .and_then(|id| Reconnect::resuming(id).ok())
        .unwrap_or_default();
    let stream = input.stream.as_slice();
    let whole = fed(limits, &resumed, &[stream]);
    let mut places: Vec<usize> = input
        .cuts
        .iter()
        .map(|cut| usize::from(*cut) % (stream.len() + 1))
        .collect();
    places.sort_unstable();
    let mut chunks = Vec::new();
    let mut start = 0;
    for place in places.into_iter().chain([stream.len()]) {
        chunks.push(&stream[start..place]);
        start = place;
    }
    assert_eq!(fed(limits, &resumed, &chunks), whole);
    let bytes: Vec<&[u8]> = stream.chunks(1).collect();
    assert_eq!(fed(limits, &resumed, &bytes), whole);
    for event in &whole.0 {
        assert!(event.data().len() <= limits.most_event() * 3);
        assert!(event.id().is_none_or(|id| !id.contains(['\r', '\n', '\0'])));
    }
    if let Some(id) = whole.2.last_event_id() {
        assert!(Reconnect::resuming(id).is_ok(), "{id:?}");
    }

    let written = input.frame;
    let mut frame = Frame::new();
    if let Some(comment) = &written.comment {
        frame = frame.comment(comment);
    }
    if let Some(retry) = written.retry {
        match frame.clone().retry(Duration::from_millis(retry)) {
            Ok(next) => frame = next,
            Err(_) => return,
        }
    }
    if let Some(id) = &written.id {
        match frame.clone().id(id) {
            Ok(next) => frame = next,
            Err(_) => {
                assert!(id.contains(['\r', '\n', '\0']));
                return;
            }
        }
    }
    if let Some(name) = &written.name {
        match frame.clone().name(name) {
            Ok(next) => frame = next,
            Err(_) => {
                assert!(name.contains(['\r', '\n']));
                return;
            }
        }
    }
    if let Some(data) = &written.data {
        frame = frame.data(data);
    }
    let wire = frame.write();
    let (events, refused, reconnect) =
        fed(Limits::default(), &Reconnect::new(), &[wire.as_bytes()]);
    assert_eq!(refused, None);
    match &written.data {
        Some(data) => {
            assert_eq!(events.len(), 1);
            let name = written.name.as_deref().filter(|name| !name.is_empty());
            assert_eq!(events[0].name(), name.unwrap_or("message"));
            assert_eq!(
                events[0].data(),
                data.replace("\r\n", "\n").replace('\r', "\n")
            );
        }
        None => assert!(events.is_empty()),
    }
    // An id a `Last-Event-ID` header cannot carry is not kept for the next
    // connection, and an event keeps it all the same.
    if let Some(id) = written
        .id
        .as_deref()
        .filter(|id| Reconnect::resuming(id).is_ok())
    {
        assert_eq!(reconnect.last_event_id().unwrap_or(""), id);
    }
    if let (Some(id), Some(event)) = (&written.id, events.first()) {
        assert_eq!(event.id().unwrap_or(""), id);
    }
    assert_eq!(reconnect.retry(), written.retry.map(Duration::from_millis));
});

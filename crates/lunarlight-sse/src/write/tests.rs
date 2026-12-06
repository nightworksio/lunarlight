use super::*;
use crate::{Event, LONGEST_RETRY, Limits, Parser, Reconnect};

/// What a reader makes of `wire`.
fn read(wire: &str) -> (Vec<Event>, Reconnect) {
    let mut parser = Parser::new(Limits::default());
    let mut events = Vec::new();
    parser.feed(wire.as_bytes(), &mut events).unwrap();
    (events, parser.finish())
}

#[test]
fn a_message_is_its_data_and_a_blank_line() {
    assert_eq!(Frame::message("hello").write(), "data: hello\n\n");
    assert_eq!(Frame::message("").write(), "data:\n\n");
    assert_eq!(Frame::new().write(), "\n");
}

#[test]
fn every_field_is_written_in_one_order() {
    let frame = Frame::new()
        .data("{}")
        .name("status")
        .unwrap()
        .id("7")
        .unwrap()
        .retry(Duration::from_millis(2500))
        .unwrap()
        .comment("resumed");
    assert_eq!(
        frame.write(),
        ": resumed\nretry: 2500\nid: 7\nevent: status\ndata: {}\n\n"
    );
    assert_eq!(frame.to_string(), frame.write());
    let (events, reconnect) = read(&frame.write());
    let event = events.first().unwrap();
    assert_eq!(
        (event.name(), event.data(), event.id()),
        ("status", "{}", Some("7"))
    );
    assert_eq!(reconnect.retry(), Some(Duration::from_millis(2500)));
}

#[test]
fn every_line_break_in_data_is_a_line_of_its_own_and_none_starts_a_field() {
    let data = "one\r\nid: 666\revent: evil\ndata: x\n\nretry: 1\r\r\n";
    let wire = Frame::message(data).write();
    assert_eq!(
        wire,
        "data: one\ndata: id: 666\ndata: event: evil\ndata: data: x\ndata:\ndata: retry: 1\ndata:\ndata:\n\n"
    );
    let (events, reconnect) = read(&wire);
    assert_eq!(events.len(), 1);
    let event = events.first().unwrap();
    assert_eq!(event.name(), "message");
    assert_eq!(event.id(), None);
    assert_eq!(
        event.data(),
        "one\nid: 666\nevent: evil\ndata: x\n\nretry: 1\n\n"
    );
    assert_eq!(reconnect.retry(), None);
}

#[test]
fn a_value_that_starts_with_a_space_keeps_it() {
    let wire = Frame::message(" padded").name(" spaced").unwrap().write();
    let (events, _) = read(&wire);
    let event = events.first().unwrap();
    assert_eq!((event.name(), event.data()), (" spaced", " padded"));
}

#[test]
fn an_id_or_a_name_that_would_end_its_line_is_refused() {
    for id in ["a\nb", "a\rb", "\r\n"] {
        assert_eq!(Frame::new().id(id), Err(Error::IdBreaksLine), "{id:?}");
        assert_eq!(Frame::new().name(id), Err(Error::NameBreaksLine), "{id:?}");
    }
    assert_eq!(Frame::new().id("a\0b"), Err(Error::IdHoldsNull));
    assert!(Frame::new().name("a\0b").is_ok());
}

#[test]
fn an_empty_id_sets_the_last_id_to_nothing() {
    let wire = [
        Frame::message("one").id("4").unwrap().write(),
        Frame::message("two").id("").unwrap().write(),
    ]
    .concat();
    assert_eq!(wire, "id: 4\ndata: one\n\nid:\ndata: two\n\n");
    let (events, reconnect) = read(&wire);
    let ids: Vec<_> = events.iter().map(Event::id).collect();
    assert_eq!(ids, [Some("4"), None]);
    assert_eq!(reconnect.last_event_id(), None);
}

#[test]
fn a_frame_with_an_id_and_no_data_sets_the_id_and_dispatches_nothing() {
    let (events, reconnect) = read(&Frame::new().id("9").unwrap().write());
    assert_eq!(events, []);
    assert_eq!(reconnect.last_event_id(), Some("9"));
}

#[test]
fn a_comment_of_several_lines_is_a_comment_on_each() {
    let wire = Frame::comment_only("beat\nstill\r\rhere").write();
    assert_eq!(wire, ": beat\n: still\n:\n: here\n\n");
    let (events, reconnect) = read(&wire);
    assert_eq!(events, []);
    assert_eq!(reconnect, Reconnect::new());
}

#[test]
fn a_retry_a_reader_would_ignore_is_refused() {
    let longest = Duration::from_millis(LONGEST_RETRY);
    assert!(Frame::new().retry(longest).is_ok());
    let longer = longest.saturating_add(Duration::from_millis(1));
    assert_eq!(Frame::new().retry(longer), Err(Error::RetryTooLong));
    assert_eq!(Frame::new().retry(Duration::MAX), Err(Error::RetryTooLong));
    assert_eq!(
        Frame::new()
            .retry(Duration::from_micros(1500))
            .unwrap()
            .write(),
        "retry: 1\n\n"
    );
}

#[test]
fn nothing_the_frame_carries_is_printed() {
    let frame = Frame::message("hunter2").comment("secret note");
    let shown = format!("{frame:?}");
    assert!(
        !shown.contains("hunter2") && !shown.contains("secret"),
        "{shown}"
    );
    assert!(shown.contains("data_bytes: Some(7)"), "{shown}");
}

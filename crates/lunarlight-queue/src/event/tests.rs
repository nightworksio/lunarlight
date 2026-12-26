use super::*;
use crate::testing::{Note, SOURCE, TYPE, event, id, note, notes};

#[test]
fn an_envelope_is_the_source_and_the_type_the_application_names() {
    let envelope = notes();
    assert_eq!(envelope.source(), SOURCE);
    assert_eq!(envelope.event_type(), TYPE);
    let both = envelope.clone().also("example.note.read").also("other");
    for (named, taken) in [
        (TYPE, true),
        ("example.note.read", true),
        ("other", true),
        ("example.note", false),
        ("", false),
    ] {
        assert_eq!(both.takes(named), taken, "{named}");
    }
    assert!(!envelope.takes("other"));
    assert_eq!(both.event_type(), TYPE);
}

#[test]
fn what_no_event_may_say_of_itself_is_refused_by_the_attribute() {
    for (source, named, attribute, kind) in [
        ("", TYPE, "source", "empty"),
        ("a b", TYPE, "source", "uri"),
        (SOURCE, "", "type", "empty"),
        (SOURCE, "a\nb", "type", "characters"),
    ] {
        let refused = Envelope::new(source, named).unwrap_err();
        assert_eq!(
            (refused.attribute(), refused.kind()),
            (Some(attribute), kind)
        );
    }
}

/// `depth` arrays, one within the other.
fn nested(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

#[test]
fn a_message_as_deep_as_one_is_sent_is_read_and_a_deeper_one_is_not_sent() {
    let envelope = notes();
    let deepest = envelope.event(&id("n-1"), &nested(128)).unwrap();
    assert_eq!(opened(&deepest.to_json()), Ok(deepest));
    let refused = envelope.event(&id("n-1"), &nested(129)).unwrap_err();
    assert_eq!(refused.kind(), "too_deep");
    let deeper = opened(&event("n-1", &nested(129))).unwrap_err();
    assert_eq!(deeper.reason(), "the document nests deeper than is read");
}

#[test]
fn an_event_is_read_up_to_two_mebibytes() {
    let of = |bytes: usize| {
        let around = event("n-1", "\"\"").len();
        opened(&event(
            "n-1",
            &format!("\"{}\"", "x".repeat(bytes - around)),
        ))
    };
    assert!(of(2 * 1024 * 1024).is_ok());
    assert_eq!(
        of(2 * 1024 * 1024 + 1).unwrap_err().reason(),
        "the event is longer than is read"
    );
}

/// What the note of an event is read as, whose data is written by `data`.
fn read_from(data: impl FnOnce(Event) -> Result<Event, EventError>) -> Result<Note, Unreadable> {
    let event = Event::new("1", "/other", TYPE).unwrap();
    held(&data(event).unwrap())
}

#[test]
fn the_data_of_an_event_is_the_message_whichever_way_it_was_written() {
    const HI: &str = r#"{"text":"hi","count":1}"#;
    let json = read_from(|event| event.with_json(Some("application/json"), HI, &WRITTEN));
    assert_eq!(json, Ok(note("hi")));
    let base64 = read_from(|event| event.with_bytes(Some("application/json"), HI));
    assert_eq!(base64, Ok(note("hi")));
    let none = read_from(|event| event.without_data(None)).unwrap_err();
    assert!(none.reason().ends_with("it has no text"), "{none}");
    let bytes = read_from(|event| event.with_bytes(None, vec![0xff])).unwrap_err();
    assert_eq!(bytes.reason(), "the event's data is no JSON");
    let text = read_from(|event| event.with_text("text/plain", HI)).unwrap_err();
    assert_eq!(text.reason(), "the event's data is no JSON");
}

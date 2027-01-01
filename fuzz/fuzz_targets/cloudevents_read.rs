//! `lunarlight_cloudevents` reads whatever another system sends as an event
//! without stopping the process, and what it reads it writes so that it
//! reads again as the same.
//!
//! The bytes are read as a document of one event, as one of a batch, whole
//! and event by event, and as
//! a message: the lines before the first empty one as its headers, each a
//! name, a `:` and a value, and what follows as its body. An event that is
//! read is written as JSON and read as itself, and as a message in each
//! mode, whose attributes are read as the texts they were. An event that is
//! not is refused by an error that names an attribute and nothing else, and
//! no limit is passed.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_cloudevents::{
    Data, Error, Event, Kind, Limits, MOST_NAME_BYTES, Message, Mode, Received,
};
use lunarlight_http::Headers;

/// Small limits, so that a short input reaches each.
fn small() -> Limits {
    Limits::new().bytes(512).depth(4).extensions(3).events(3)
}

fuzz_target!(|data: &[u8]| {
    for limits in [Limits::new(), small()] {
        match Event::from_json(data, &limits) {
            Ok(event) => taken(&event, &limits),
            Err(error) => refused(&error, None),
        }
        match Event::batch_from_json(data, &limits) {
            Ok(events) => batch(&events, &limits),
            Err(error) => refused(&error, Some(limits.most_events())),
        }
        each(data, &limits);
        message(data, &limits);
    }
});

/// An event that was read within `limits`.
fn taken(event: &Event, limits: &Limits) {
    assert!(event.extensions().count() <= limits.most_extensions());
    assert!(!event.id().is_empty() && !event.source().is_empty());
    assert!(!event.event_type().is_empty());
    assert_eq!(event.time().is_some(), event.time().map(str::len) > Some(0));
    let _ = (event.moment(), event.trace(), format!("{event:?}"));

    let written = event.to_json();
    let read = Event::from_json(written.as_bytes(), &wide());
    assert_eq!(read.as_ref(), Ok(event));

    let message = Message::structured(event);
    let read = Received::read(&message.headers, &message.body, &wide()).unwrap();
    assert_eq!(
        (read.mode, read.events.as_slice()),
        (Mode::Structured, std::slice::from_ref(event))
    );
    headers(event);
}

/// The event in the binary mode, each attribute read as the text it was.
fn headers(event: &Event) {
    let message = match Message::binary(event) {
        Ok(message) => message,
        // Data of an event format would be read as the event.
        Err(error) if error.reason() == Kind::Mode => {
            assert_ne!(Mode::of(event.content_type()), Ok(Mode::Binary));
            return;
        }
        Err(error) => {
            assert_eq!(error.reason(), Kind::Charset);
            assert!(matches!(event.data(), Some(Data::Text(_))));
            return;
        }
    };
    assert_eq!(message.headers.unsendable(), None);
    assert_eq!(message.body, event.data().map_or(&[][..], Data::as_bytes));
    let read = match Received::read(&message.headers, &message.body, &wide()) {
        Ok(read) => read,
        Err(error) => {
            // Bytes a document held as base64 under the name of JSON, which
            // a body of that type is read as.
            assert_eq!(error.attribute(), Some("data"));
            assert!(matches!(event.data(), Some(Data::Bytes(_))));
            return;
        }
    };
    assert_eq!(read.mode, Mode::Binary);
    let [read] = read.events.as_slice() else {
        panic!("a message in the binary mode is one event");
    };
    assert_eq!(
        (read.id(), read.source(), read.event_type()),
        (event.id(), event.source(), event.event_type())
    );
    assert_eq!(
        (read.subject(), read.time(), read.schema()),
        (event.subject(), event.time(), event.schema())
    );
    let texts = |event: &Event| -> Vec<(String, String)> {
        event
            .extensions()
            .map(|(name, value)| (name.to_owned(), value.text().into_owned()))
            .collect()
    };
    assert_eq!(texts(read), texts(event));
}

/// A batch that was read within `limits`.
fn batch(events: &[Event], limits: &Limits) {
    assert!(events.len() <= limits.most_events());
    let written = Event::batch_to_json(events);
    let read = Event::batch_from_json(written.as_bytes(), &wide());
    assert_eq!(read.as_deref(), Ok(events));
    for event in events {
        taken(event, limits);
    }
}

/// The bytes as a batch whose events are answered one by one: each is what
/// the strict reader reads, or is refused in its own place.
fn each(data: &[u8], limits: &Limits) {
    let whole = Event::batch_from_json(data, limits);
    match Event::each_of_batch(data, limits) {
        Ok(read) => {
            assert!(read.len() <= limits.most_events());
            for (place, read) in read.iter().enumerate() {
                match read {
                    Ok(event) => taken(event, limits),
                    Err(error) => {
                        assert_eq!(error.event(), Some(place));
                        refused(error, Some(limits.most_events()));
                    }
                }
            }
            if let Ok(whole) = whole {
                assert_eq!(read.into_iter().collect::<Result<Vec<_>, _>>(), Ok(whole));
            }
        }
        Err(error) => {
            assert_eq!(error.event(), None);
            assert!(whole.is_err());
        }
    }
}

/// The bytes as a message.
fn message(data: &[u8], limits: &Limits) {
    let end = data
        .windows(2)
        .position(|pair| pair == b"\n\n")
        .unwrap_or(data.len());
    let head = String::from_utf8_lossy(&data[..end]).into_owned();
    let body = data.get(end + 2..).unwrap_or_default();
    let headers = Headers::received(
        head.split('\n')
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.to_owned(), value.to_owned())),
    );
    match Received::read(&headers, body, limits) {
        Ok(received) => {
            assert!(body.len() <= limits.most_bytes());
            assert!(received.mode == Mode::Batched || received.events.len() == 1);
            for event in &received.events {
                taken(event, limits);
            }
        }
        Err(error) => refused(&error, Some(limits.most_events())),
    }
}

/// An event that was not read: the error names an attribute alone, and an
/// event only where a batch of at most `events` was read.
fn refused(error: &Error, events: Option<usize>) {
    assert!(!error.kind().is_empty() && !error.to_string().is_empty());
    if let Some(attribute) = error.attribute() {
        assert!(!attribute.is_empty() && attribute.len() <= MOST_NAME_BYTES);
        assert!(
            attribute == "data_base64"
                || attribute
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        );
    }
    if let Some(event) = error.event() {
        assert!(events.is_some_and(|events| event < events));
    }
}

/// Limits past anything an input within the default ones is written as.
fn wide() -> Limits {
    let limits = Limits::new();
    limits
        .bytes(limits.most_bytes() * 8)
        .depth(limits.most_depth() * 2)
}

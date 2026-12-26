use lunarlight_http::Method;
use lunarlight_secret::SecretText;

use super::*;
use crate::testing::{self, about};

/// The headers of the least event, and `more`.
fn headers(more: &[(&str, &str)]) -> Headers {
    let least = [
        ("ce-specversion", "1.0"),
        ("CE-ID", "1"),
        ("ce-source", "/s"),
        ("ce-type", "t"),
    ];
    Headers::received(least.iter().chain(more).copied())
}

fn read(more: &[(&str, &str)], body: &[u8]) -> Result<Event, Error> {
    let received = Received::read(&headers(more), body, &Limits::new())?;
    assert_eq!(received.mode, Mode::Binary);
    assert_eq!(received.events.len(), 1);
    Ok(received.events[0].clone())
}

/// Why a message is refused, and the attribute it is refused for.
fn refused(more: &[(&str, &str)], body: &[u8]) -> (Kind, Option<String>) {
    testing::refused(read(more, body))
}

/// The headers of `message`, as it is sent.
fn sent(message: &Message) -> Vec<(String, String)> {
    message
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().to_string()))
        .collect()
}

#[test]
fn a_mode_is_told_by_the_content_type() {
    for (content_type, mode) in [
        (None, Ok(Mode::Binary)),
        (Some("text/plain"), Ok(Mode::Binary)),
        (Some("not a type"), Ok(Mode::Binary)),
        (Some("application/cloudevents+json"), Ok(Mode::Structured)),
        (
            Some(" Application/CloudEvents+JSON; charset=UTF-8"),
            Ok(Mode::Structured),
        ),
        (
            Some("application/cloudevents-batch+json"),
            Ok(Mode::Batched),
        ),
        (Some("application/cloudevents+avro"), Err(Kind::Mode)),
        (Some("\tApplication/cloudevents"), Err(Kind::Mode)),
        (Some("application/cloudevents-batch+avro"), Err(Kind::Mode)),
    ] {
        let told = Mode::of(content_type).map_err(|error| error.reason());
        assert_eq!(told, mode, "{content_type:?}");
    }
}

#[test]
fn an_attribute_is_escaped_in_its_header_and_read_back() {
    let event = Event::new("a%b", "/s", "t")
        .and_then(|event| event.with_subject("Euro € 😀 \"x\" ~!^`{|}\\"))
        .and_then(|event| event.with_extension("flag", true))
        .and_then(|event| event.with_extension("count", -5))
        .unwrap();
    let message = Message::binary(&event).unwrap();
    let written: Vec<_> = sent(&message);
    let expected = [
        ("ce-specversion", "1.0"),
        ("ce-id", "a%25b"),
        ("ce-source", "/s"),
        ("ce-type", "t"),
        (
            "ce-subject",
            "Euro%20%E2%82%AC%20%F0%9F%98%80%20%22x%22%20~!^`{|}\\",
        ),
        ("ce-count", "-5"),
        ("ce-flag", "true"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(written, expected);
    assert_eq!(message.body, Vec::<u8>::new());
    assert_eq!(message.headers.unsendable(), None);

    let read = Received::read(&message.headers, &message.body, &Limits::new()).unwrap();
    assert_eq!(read.events[0].subject(), event.subject());
    // A header has a text for each value, which its reader asks for the
    // type it has.
    let count = read.events[0].extension("count").unwrap();
    assert_eq!((count, count.integer()), (&Value::from("-5"), Some(-5)));
}

#[test]
fn a_quoted_value_is_read_as_an_earlier_binding_wrote_it() {
    for (value, text) in [
        (r#""a b""#, "a b"),
        (r#""a \"b\\c""#, r#"a "b\c"#),
        (r#"a "b c" d"#, "a b c d"),
        (r"a\b", r"a\b"),
        ("\t a%20b ", "a b"),
        ("%e2%82%ac", "€"),
        ("50%", "50%"),
        ("%2541", "%41"),
        // The quotes are read before the escapes, whatever they part.
        (r#""%""41""#, "A"),
    ] {
        let read = read(&[("ce-x", value)], b"").unwrap();
        assert_eq!(read.extension("x"), Some(&Value::from(text)), "{value}");
    }
    for value in [
        r#""a"#,
        r#""a\"#,
        "%C0%A0",
        "%ff",
        "caf\u{e9}",
        "\"\\\u{e9}\"",
    ] {
        assert_eq!(
            refused(&[("ce-x", value)], b""),
            about(Kind::Escape, "x"),
            "{value}"
        );
    }
    assert_eq!(
        refused(&[("ce-x", "a%0Ab")], b""),
        about(Kind::Characters, "x")
    );
}

#[test]
fn a_header_that_is_no_attribute_is_passed_over_or_refused() {
    let read = read(&[("authorization", "Bearer x"), ("cex", "y")], b"").unwrap();
    assert_eq!(read.extensions().count(), 0);
    assert_eq!(refused(&[("ce-a-b", "x")], b""), (Kind::Name, None));
    assert_eq!(refused(&[("ce-", "x")], b""), (Kind::Name, None));
    assert_eq!(refused(&[("ce-data", "x")], b""), about(Kind::Name, "data"));
    assert_eq!(
        refused(&[("ce-datacontenttype", "a/b")], b""),
        about(Kind::Name, "datacontenttype")
    );
    assert_eq!(refused(&[("Ce-Id", "2")], b""), about(Kind::Repeated, "id"));
    assert_eq!(
        refused(&[("content-type", "a/b"), ("Content-Type", "a/b")], b""),
        about(Kind::Repeated, "datacontenttype")
    );
    assert_eq!(
        refused(&[("content-type", "text")], b"x"),
        about(Kind::MediaType, "datacontenttype")
    );
}

#[test]
fn a_body_is_data_of_its_media_type() {
    let typed = |media: &str, body: &[u8]| read(&[("content-type", media)], body).unwrap();
    let json = typed(" application/json ", b" {\"a\": 1.0} ");
    assert_eq!(json.data(), Some(&Data::Json("{\"a\": 1.0}".to_owned())));
    assert_eq!(json.content_type(), Some("application/json"));
    assert_eq!(
        typed("text/plain", b"x").data(),
        Some(&Data::Bytes(b"x".to_vec()))
    );
    let empty = typed("application/json", b"");
    assert_eq!(
        (empty.data(), empty.content_type()),
        (None, Some("application/json"))
    );
    let bare = read(&[], b"[1]").unwrap();
    assert_eq!(
        (bare.data(), bare.content_type()),
        (Some(&Data::Bytes(b"[1]".to_vec())), None)
    );

    let json = [("content-type", "application/json")];
    assert_eq!(refused(&json, b"I'm a string"), about(Kind::Data, "data"));
    assert_eq!(refused(&json, b"\"\xff\""), about(Kind::Data, "data"));
    assert_eq!(
        refused(&json, b"{\"a\":1,\"a\":1}"),
        about(Kind::Repeated, "data")
    );
}

#[test]
fn a_message_is_bounded_with_its_attributes() {
    // The names without their prefix, their values, and the body.
    let size = "specversion1.0id1source/stypet".len() + 1;
    let read = |bytes: usize| {
        Received::read(
            &headers(&[("x-more", "yyy")]),
            b"x",
            &Limits::new().bytes(bytes),
        )
        .map(|received| received.events.len())
        .map_err(|error| error.reason())
    };
    assert_eq!(read(size), Ok(1));
    assert_eq!(read(size - 1), Err(Kind::TooLarge));
}

#[test]
fn a_document_is_the_body_of_the_other_modes() {
    let limits = Limits::new();
    let event = Event::new("1", "/s", "t").unwrap();
    let message = Message::structured(&event);
    assert_eq!(
        sent(&message),
        [("content-type".to_owned(), EVENT_JSON.to_owned())]
    );
    assert_eq!(message.body, event.to_json().into_bytes());
    let received = Received::read(&message.headers, &message.body, &limits).unwrap();
    assert_eq!(
        (received.mode, received.events),
        (Mode::Structured, vec![event.clone()])
    );

    let events = vec![event.clone(), event];
    let message = Message::batched(&events);
    assert_eq!(
        sent(&message),
        [("content-type".to_owned(), BATCH_JSON.to_owned())]
    );
    let received = Received::read(&message.headers, &message.body, &limits).unwrap();
    assert_eq!((received.mode, received.events), (Mode::Batched, events));
}

#[test]
fn the_media_type_of_json_is_said_where_the_event_left_it_out() {
    let limits = Limits::new();
    let content_type = |event: Result<Event, Error>| {
        let message = Message::binary(&event.unwrap()).unwrap();
        let held = message.headers.get("content-type");
        held.map(|value| value.expose().to_string())
    };
    let event = || Event::new("1", "/s", "t").unwrap();
    let json = Some("application/json".to_owned());
    assert_eq!(content_type(event().with_json(None, "1", &limits)), json);
    let vendor = Some("a/x+json");
    let said = content_type(event().with_json(vendor, "1", &limits));
    assert_eq!(said.as_deref(), vendor);
    assert_eq!(content_type(event().with_bytes(None, *b"1")), None);
    assert_eq!(content_type(Ok(event())), None);
}

/// A receiver tells the mode by the media type of the data alone, and would
/// read the data as the event.
#[test]
fn data_of_an_event_format_is_not_sent_in_the_binary_mode() {
    let least = || Event::new("1", "/s", "t").unwrap();
    for media in [EVENT_JSON, BATCH_JSON, "Application/CloudEvents+JSON; a=b"] {
        let event = least().with_json(Some(media), "{}", &Limits::new());
        let refused = Message::binary(&event.unwrap());
        assert_eq!(
            testing::refused(refused),
            about(Kind::Mode, "datacontenttype")
        );
    }
    let other = least().with_bytes(Some("application/cloudevents+avro"), "x");
    let refused = Message::binary(&other.unwrap());
    assert_eq!(
        testing::refused(refused),
        about(Kind::Mode, "datacontenttype")
    );
    let none = least().without_data(Some(EVENT_JSON)).unwrap();
    assert!(Message::binary(&none).is_err());
    assert_ne!(Message::structured(&none).body, b"");
}

#[test]
fn a_text_is_carried_in_utf_8_alone() {
    let carried = |media: &str, text: &str| {
        let event = Event::new("1", "/s", "t").unwrap().with_text(media, text);
        Message::binary(&event.unwrap())
            .map(|message| message.body)
            .map_err(|error| (error.reason(), error.attribute().map(str::to_owned)))
    };
    let refused = Err(about(Kind::Charset, "datacontenttype"));
    assert_eq!(carried("text/plain", "é"), Ok("é".as_bytes().to_vec()));
    assert_eq!(
        carried("text/plain; charset=UTF-8", "é"),
        Ok("é".as_bytes().to_vec())
    );
    assert_eq!(
        carried("text/plain; charset=us-ascii", "e"),
        Ok(b"e".to_vec())
    );
    assert_eq!(carried("text/plain; charset=us-ascii", "é"), refused);
    assert_eq!(carried("text/plain; charset=iso-8859-1", "e"), refused);
}

#[test]
fn a_request_carries_a_message_in_place_of_what_it_had() {
    let event = Event::new("1", "/s", "t").unwrap();
    let request = Request::new(Method::Post, SecretText::plain("https://example.com/"))
        .header("Content-Type", SecretText::plain("text/plain"))
        .header("x-kept", SecretText::plain("y"));
    let request = Message::structured(&event).onto(request);
    let types: Vec<_> = request
        .headers
        .all("content-type")
        .map(|value| value.expose().to_string())
        .collect();
    assert_eq!(types, [EVENT_JSON]);
    assert!(request.headers.get("x-kept").is_some());
    assert_eq!(request.body, event.to_json().into_bytes());
}

#[test]
fn a_debug_shows_the_names_of_headers_and_the_length_of_a_body() {
    let event = Event::new("1", "/s", "t")
        .and_then(|event| event.with_text("text/plain", "hunter2"))
        .unwrap();
    let shown = format!("{:?}", Message::binary(&event).unwrap());
    assert_eq!(
        shown,
        concat!(
            r#"Message { headers: ["ce-specversion", "ce-id", "ce-source", "ce-type", "#,
            r#""content-type"], body: 7 }"#
        )
    );
}

#[test]
fn a_mode_has_its_name() {
    let names = [Mode::Binary, Mode::Structured, Mode::Batched].map(Mode::name);
    assert_eq!(names, ["binary", "structured", "batched"]);
}

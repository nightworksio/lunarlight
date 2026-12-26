use lunarlight_trace::{SpanId, TraceId, TraceState};

use super::*;

fn event() -> Event {
    Event::new("1", "/s", "t").unwrap()
}

fn kind(made: Result<Event, Error>) -> (Kind, Option<String>) {
    let error = made.expect_err("a refusal");
    (error.reason(), error.attribute().map(str::to_owned))
}

fn about(kind: Kind, name: &str) -> (Kind, Option<String>) {
    (kind, Some(name.to_owned()))
}

#[test]
fn each_attribute_is_held_to_its_rule_as_it_is_given() {
    assert_eq!(kind(Event::new("", "/s", "t")), about(Kind::Empty, "id"));
    assert_eq!(kind(Event::new("1", "", "t")), about(Kind::Empty, "source"));
    assert_eq!(kind(Event::new("1", "/s", "")), about(Kind::Empty, "type"));
    assert_eq!(
        kind(Event::new("1\n", "/s", "t")),
        about(Kind::Characters, "id")
    );
    assert_eq!(
        kind(Event::new("1", "a b", "t")),
        about(Kind::Uri, "source")
    );
    assert_eq!(
        kind(Event::new("1", "/s", "t\0")),
        about(Kind::Characters, "type")
    );
    assert_eq!(
        kind(event().with_subject("")),
        about(Kind::Empty, "subject")
    );
    assert_eq!(kind(event().with_time("")), about(Kind::Empty, "time"));
    assert_eq!(kind(event().with_time("noon")), about(Kind::Time, "time"));
    assert_eq!(
        kind(event().with_schema("/s")),
        about(Kind::Uri, "dataschema")
    );
    assert_eq!(
        kind(event().with_schema("")),
        about(Kind::Empty, "dataschema")
    );
}

#[test]
fn what_is_given_is_answered() {
    let event = event()
        .with_subject("x")
        .and_then(|event| event.with_time("2018-04-05T19:31:00+02:00"))
        .and_then(|event| event.with_schema("https://example.com/s"))
        .and_then(|event| event.with_extension("n", 5))
        .and_then(|event| event.with_text("text/plain", "words"))
        .unwrap();
    assert_eq!(
        (event.id(), event.source(), event.event_type()),
        ("1", "/s", "t")
    );
    assert_eq!(event.subject(), Some("x"));
    assert_eq!(event.time(), Some("2018-04-05T19:31:00+02:00"));
    let at: Timestamp = "2018-04-05T17:31:00Z".parse().unwrap();
    assert_eq!(event.moment(), Some(at));
    assert_eq!(event.schema(), Some("https://example.com/s"));
    assert_eq!(event.extension("n"), Some(&Value::Integer(5)));
    assert_eq!(event.extension("m"), None);
    assert_eq!(event.content_type(), Some("text/plain"));
    assert_eq!(event.data(), Some(&Data::Text("words".to_owned())));

    let event = event.at(at).unwrap().without_data(Some("a/b")).unwrap();
    assert_eq!(event.time(), Some("2018-04-05T17:31:00Z"));
    assert_eq!((event.content_type(), event.data()), (Some("a/b"), None));
    assert_eq!(event.without_data(None).unwrap().content_type(), None);
    assert_eq!(self::event().moment(), None);
}

#[test]
fn a_moment_before_the_year_0_is_no_time() {
    assert_eq!(kind(event().at(Timestamp::MIN)), about(Kind::Time, "time"));
}

#[test]
fn an_extension_takes_no_name_of_the_specification_and_the_last_value() {
    for name in TAKEN {
        assert_eq!(
            kind(event().with_extension(name, "x")),
            about(Kind::Name, name)
        );
    }
    assert_eq!(kind(event().with_extension("A", "x")), (Kind::Name, None));
    assert_eq!(
        kind(event().with_extension("a", "\u{1}")),
        about(Kind::Characters, "a")
    );
    let event = event()
        .with_extension("a", 1)
        .unwrap()
        .with_extension("a", true)
        .unwrap();
    assert_eq!(
        event.extensions().collect::<Vec<_>>(),
        [("a", &Value::Boolean(true))]
    );
}

#[test]
fn data_is_given_as_what_its_media_type_says() {
    let limits = Limits::new();
    for media in [
        "application/json",
        "text/json",
        "application/x+json; charset=utf-8",
    ] {
        let event = event().with_json(Some(media), " [1] ", &limits).unwrap();
        assert_eq!(event.data(), Some(&Data::Json("[1]".to_owned())), "{media}");
        assert_eq!(event.content_type(), Some(media));
        assert_eq!(
            kind(self::event().with_text(media, "x")),
            about(Kind::Data, "data")
        );
    }
    let given = |media: Option<&str>, text: &str, limits: &Limits| {
        kind(event().with_json(media, text, limits))
    };
    assert_eq!(
        given(Some("text/plain"), "1", &limits),
        about(Kind::Data, "data")
    );
    assert_eq!(
        given(Some("a/jsonx"), "1", &limits),
        about(Kind::Data, "data")
    );
    assert_eq!(given(None, "{", &limits), about(Kind::Data, "data"));
    assert_eq!(
        given(None, r#"{"a":1,"a":1}"#, &limits),
        about(Kind::Repeated, "data")
    );
    assert_eq!(
        given(None, "10", &limits.bytes(1)),
        about(Kind::TooLarge, "data")
    );
    assert_eq!(
        given(None, "[[]]", &limits.depth(1)),
        about(Kind::TooDeep, "data")
    );

    let bytes = event().with_bytes(None, [0, 1]).unwrap();
    assert_eq!(
        (bytes.content_type(), bytes.data()),
        (None, Some(&Data::Bytes(vec![0, 1])))
    );
}

#[test]
fn a_media_type_is_one_a_header_carries_as_it_is() {
    for media in ["text", "text/plain ", " text/plain", "a/b; x=\"\u{e9}\""] {
        assert_eq!(
            kind(event().with_bytes(Some(media), *b"x")),
            about(Kind::MediaType, "datacontenttype"),
            "{media}"
        );
    }
    assert_eq!(
        kind(event().without_data(Some(""))),
        about(Kind::Empty, "datacontenttype")
    );
    assert_eq!(
        kind(event().with_text("x", "y")),
        about(Kind::MediaType, "datacontenttype")
    );
}

#[test]
fn an_event_carries_the_context_of_a_span() {
    let trace = TraceId::from_hex("0af7651916cd43dd8448eb211c80319c").unwrap();
    let span = SpanId::from_hex("b9c7c989f97918e1").unwrap();
    let state = TraceState::read(["rojo=1,congo=2"]).unwrap();
    let context = SpanContext::new(trace, span, true);

    let event = event().with_trace(&context.clone().with_state(state.clone()));
    assert_eq!(
        event.extension("traceparent"),
        Some(&Value::from(
            "00-0af7651916cd43dd8448eb211c80319c-b9c7c989f97918e1-01"
        ))
    );
    assert_eq!(
        event.extension("tracestate"),
        Some(&Value::from("rojo=1,congo=2"))
    );
    let read = event.trace().unwrap();
    assert_eq!(
        (read.trace_id(), read.span_id(), read.is_sampled()),
        (trace, span, true)
    );
    assert_eq!(read.state(), &state);

    // A context with no state takes the state of the one before it away.
    let event = event.with_trace(&context);
    assert_eq!(event.extension("tracestate"), None);
    assert!(event.trace().unwrap().state().is_empty());
}

#[test]
fn a_context_that_cannot_be_read_is_none() {
    assert_eq!(event().trace(), None);
    let unread = event().with_extension("traceparent", "00-0-0-0").unwrap();
    assert_eq!(unread.trace(), None);
    let number = event().with_extension("traceparent", 5).unwrap();
    assert_eq!(number.trace(), None);
}

#[test]
fn a_debug_shows_names_and_lengths_and_no_value() {
    let event = event()
        .with_extension("apikey", "hunter2")
        .and_then(|event| event.with_text("text/plain", "hunter2"))
        .unwrap();
    assert_eq!(
        format!("{event:?}"),
        concat!(
            r#"Event { id: "1", type: "t", "#,
            r#"attributes: ["source", "datacontenttype", "apikey"], "#,
            "data: Some(Text(7 bytes)) }"
        )
    );
    assert_eq!(
        format!("{:?}", Data::Json("[1]".to_owned())),
        "Json(3 bytes)"
    );
    assert_eq!(format!("{:?}", Data::Bytes(vec![0])), "Bytes(1 bytes)");
}

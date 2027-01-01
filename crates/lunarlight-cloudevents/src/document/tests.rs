use super::*;
use crate::testing::{about, refused};

const LEAST: &str = r#""specversion":"1.0","id":"1","source":"/s","type":"t""#;

/// The event of the least attributes and `more`, read.
fn read_with(more: &str) -> Result<Event, Error> {
    Event::from_json(format!("{{{LEAST}{more}}}").as_bytes(), &Limits::new())
}

#[test]
fn an_event_is_written_as_it_was_read() {
    for more in [
        "",
        r#","datacontenttype":"text/plain","data":"a\nb""#,
        r#","data":{"b":1.50,"a":12345678901234567890}"#,
        r#","data":null"#,
        r#","data_base64":"AAH/""#,
        r#","dataschema":"https://example.com/s","subject":"x","time":"2018-04-05T17:31:00.5+02:00","a":true,"b":-3,"c":"","data":[ 1 ]"#,
    ] {
        let event = read_with(more).unwrap();
        assert_eq!(event.to_json(), format!("{{{LEAST}{more}}}"));
    }
}

#[test]
fn what_is_null_is_not_set_and_what_is_unknown_is_kept() {
    let event = read_with(r#","subject":null,"gone":null,"kept":"v""#).unwrap();
    assert_eq!(event.subject(), None);
    let kept: Vec<_> = event.extensions().collect();
    assert_eq!(kept, [("kept", &Value::from("v"))]);
    assert_eq!(
        refused(Event::from_json(
            br#"{"specversion":"1.0","id":null,"source":"/s","type":"t"}"#,
            &Limits::new()
        )),
        about(Kind::Missing, "id")
    );
}

#[test]
fn a_value_of_no_type_is_refused_by_its_attribute() {
    for value in ["1.5", "1e2", "2147483648", "[]", "{}"] {
        assert_eq!(
            refused(read_with(&format!(r#","x":{value}"#))),
            about(Kind::Type, "x"),
            "{value}"
        );
    }
    assert_eq!(
        refused(read_with(r#","subject":1"#)),
        about(Kind::Type, "subject")
    );
    assert_eq!(
        refused(read_with(r#","time":true"#)),
        about(Kind::Type, "time")
    );
    assert_eq!(refused(read_with(r#","a_b":null"#)), (Kind::Name, None));
}

#[test]
fn the_data_is_as_its_media_type_and_its_member_say() {
    let text = r#","datacontenttype":"text/plain","data""#;
    assert_eq!(
        refused(read_with(&format!("{text}:1"))),
        about(Kind::Data, "data")
    );
    assert_eq!(
        refused(read_with(r#","data":1,"data_base64":"AA==""#)),
        about(Kind::BothData, "data")
    );
    for base64 in ["1", "null", r#""AA""#, r#""_w==""#] {
        assert_eq!(
            refused(read_with(&format!(r#","data_base64":{base64}"#))),
            about(Kind::Base64, "data_base64"),
            "{base64}"
        );
    }
}

#[test]
fn a_document_that_is_no_event_says_why() {
    let limits = Limits::new();
    let refused = |bytes: &[u8]| Event::from_json(bytes, &limits).unwrap_err().reason();
    assert_eq!(refused(b"{"), Kind::Json);
    assert_eq!(refused(b"\"\xff\""), Kind::Json);
    assert_eq!(refused(b"[]"), Kind::NotAnEvent);
    assert_eq!(refused(br#"{"data":{"a":1,"a":2}}"#), Kind::Repeated);
    let refused = |bytes: &[u8]| Event::batch_from_json(bytes, &limits).unwrap_err().reason();
    assert_eq!(refused(b"{}"), Kind::NotABatch);
    assert_eq!(refused(b"[1]"), Kind::NotAnEvent);
}

#[test]
fn each_limit_is_taken_at_its_bound_and_refused_past_it() {
    let document = format!(r#"{{{LEAST},"a":1,"b":2,"data":[]}}"#);
    let read = |limits: Limits| {
        Event::from_json(document.as_bytes(), &limits)
            .map(|event| event.extensions().count())
            .map_err(|error| error.reason())
    };
    let limits = Limits::new();
    assert_eq!(read(limits.bytes(document.len())), Ok(2));
    assert_eq!(read(limits.bytes(document.len() - 1)), Err(Kind::TooLarge));
    assert_eq!(read(limits.depth(2)), Ok(2));
    assert_eq!(read(limits.depth(1)), Err(Kind::TooDeep));
    assert_eq!(read(limits.extensions(2)), Ok(2));
    assert_eq!(read(limits.extensions(1)), Err(Kind::TooManyExtensions));

    // The bytes are counted before they are read as text.
    let bytes = Event::from_json(b"\xff\xff", &limits.bytes(1)).unwrap_err();
    assert_eq!(bytes.reason(), Kind::TooLarge);

    let batch = format!("[{{{LEAST}}},{{{LEAST}}}]");
    let read = |events: usize| {
        Event::batch_from_json(batch.as_bytes(), &limits.events(events))
            .map(|events| events.len())
            .map_err(|error| error.reason())
    };
    assert_eq!((read(2), read(1)), (Ok(2), Err(Kind::TooManyEvents)));
}

#[test]
fn a_batch_is_read_whole_and_says_which_event_is_off() {
    let limits = Limits::new();
    assert_eq!(Event::batch_from_json(b"[]", &limits), Ok(vec![]));
    assert_eq!(Event::batch_to_json(&[]), "[]");

    let batch = format!("[{{{LEAST}}},{{{LEAST},\"data\":1}}]");
    let events = Event::batch_from_json(batch.as_bytes(), &limits).unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(Event::batch_to_json(&events), batch);

    let error = Event::batch_from_json(format!("[{{{LEAST}}},{{}}]").as_bytes(), &limits);
    assert_eq!(
        error.unwrap_err().to_string(),
        "event 1: specversion: a required attribute is missing"
    );
}

#[test]
fn each_event_of_a_batch_is_answered_by_itself() {
    let limits = Limits::new();
    let deep = "[".repeat(200_000) + &"]".repeat(200_000);
    let batch = format!(
        "[{{{LEAST}}},{{}},1,[],{{{LEAST},\"data\":{deep}}},{{{LEAST},\"data\":{{\"a\":1,\"a\":2}}}},{{\"id\":nul}},{{{LEAST},\"data\":2}}]"
    );
    let read = Event::each_of_batch(batch.as_bytes(), &limits).unwrap();
    let said: Vec<_> = read
        .iter()
        .map(|read| {
            read.as_ref()
                .map(|event| event.id())
                .map_err(|error| (error.reason(), error.event()))
        })
        .collect();
    assert_eq!(
        said,
        [
            Ok("1"),
            Err((Kind::Missing, Some(1))),
            Err((Kind::NotAnEvent, Some(2))),
            Err((Kind::NotAnEvent, Some(3))),
            Err((Kind::TooDeep, Some(4))),
            Err((Kind::Repeated, Some(5))),
            Err((Kind::Json, Some(6))),
            Ok("1"),
        ]
    );
    // Where every event is one, it is what the strict reader answers.
    let whole = format!("[{{{LEAST}}},{{{LEAST},\"data\":[1]}}]");
    let strict = Event::batch_from_json(whole.as_bytes(), &limits).unwrap();
    let each: Result<Vec<_>, _> = Event::each_of_batch(whole.as_bytes(), &limits)
        .unwrap()
        .into_iter()
        .collect();
    assert_eq!(each, Ok(strict));
}

#[test]
fn a_batch_that_is_none_has_no_events_to_answer() {
    let limits = Limits::new();
    let batch = format!("[{{{LEAST}}},{{{LEAST}}}]");
    let read = |document: &str, limits: Limits| {
        Event::each_of_batch(document.as_bytes(), &limits)
            .map(|read| read.iter().filter(|read| read.is_ok()).count())
            .map_err(|error| (error.reason(), error.event()))
    };
    assert_eq!(read("[]", limits), Ok(0));
    for (document, kind) in [
        ("{}", Kind::NotABatch),
        ("1", Kind::NotABatch),
        ("[", Kind::Json),
        ("[{},]", Kind::Json),
    ] {
        assert_eq!(read(document, limits), Err((kind, None)), "{document}");
    }
    assert_eq!(read(&batch, limits.bytes(batch.len())), Ok(2));
    assert_eq!(
        read(&batch, limits.bytes(batch.len() - 1)),
        Err((Kind::TooLarge, None))
    );
    assert_eq!(read(&batch, limits.events(2)), Ok(2));
    assert_eq!(
        read(&batch, limits.events(1)),
        Err((Kind::TooManyEvents, None))
    );
    assert_eq!(read(&batch, limits.depth(2)), Ok(2));
    assert_eq!(read(&batch, limits.depth(1)), Err((Kind::TooDeep, None)));
}

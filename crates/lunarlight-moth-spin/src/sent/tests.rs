use http::StatusCode;

use super::*;

/// A `201` of `body`, with a type, two cookies and its length.
fn response(body: &[u8]) -> Response {
    http::Response::builder()
        .status(StatusCode::CREATED)
        .header("content-type", "text/plain")
        .header("set-cookie", "a=1")
        .header("set-cookie", "b=2")
        .header("content-length", body.len().to_string())
        .body(body.to_vec())
        .unwrap()
}

/// `(name, value)` as a field is sent.
fn field(name: &str, value: &str) -> (String, Vec<u8>) {
    (name.to_owned(), value.as_bytes().to_vec())
}

#[test]
fn a_response_is_its_status_its_fields_in_order_and_its_body() {
    let sent = Sent::of(response(b"made"), false);
    assert_eq!(sent.status, 201);
    assert_eq!(
        sent.fields,
        [
            field("content-type", "text/plain"),
            field("set-cookie", "a=1"),
            field("set-cookie", "b=2"),
            field("content-length", "4"),
        ]
    );
    assert_eq!(sent.body, b"made");
}

#[test]
fn the_answer_to_a_head_announces_no_length_it_does_not_send() {
    let mut answered = response(b"made");
    answered.body_mut().clear();
    let sent = Sent::of(answered, true);
    assert_eq!(
        sent.fields,
        [
            field("content-type", "text/plain"),
            field("set-cookie", "a=1"),
            field("set-cookie", "b=2"),
        ]
    );
    assert_eq!(sent.body, b"");
}

#[test]
fn a_response_sent_shows_no_value_and_no_body() {
    let sent = Sent::of(response(b"tok-4f9a"), false);
    assert_eq!(
        format!("{sent:?}"),
        "Sent { status: 201, fields: [\"content-type\", \"set-cookie\", \"set-cookie\", \"content-length\"], body: 8 bytes }"
    );
}

#[test]
fn what_the_application_could_not_answer_is_a_status_alone() {
    for (unserved, status) in [
        (Unserved::Unbuilt, 503),
        (Unserved::Unstarted, 503),
        (Unserved::Unread, 400),
        (Unserved::Waited, 500),
    ] {
        let sent = Sent::unserved(unserved);
        assert_eq!(sent.status, status, "{unserved}");
        assert_eq!(sent.fields, Vec::<(String, Vec<u8>)>::new());
        assert_eq!(sent.body, b"");
    }
}

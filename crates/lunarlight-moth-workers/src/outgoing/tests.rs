use http::HeaderValue;

use super::*;

fn response(status: u16, body: &[u8]) -> Response {
    http::Response::builder()
        .status(status)
        .header("content-type", "text/plain")
        .header("set-cookie", "a=1")
        .header("set-cookie", "b=2")
        .body(body.to_vec())
        .unwrap()
}

#[test]
fn a_response_is_its_status_its_headers_in_order_and_its_body() {
    let outgoing = Outgoing::from(response(201, b"made"));
    assert_eq!(outgoing.status, 201);
    assert_eq!(
        outgoing.headers,
        [
            ("content-type".to_owned(), "text/plain".to_owned()),
            ("set-cookie".to_owned(), "a=1".to_owned()),
            ("set-cookie".to_owned(), "b=2".to_owned()),
        ]
    );
    assert_eq!(outgoing.body.as_deref(), Some(&b"made"[..]));
}

#[test]
fn each_byte_of_a_value_is_the_character_of_its_own_number() {
    let mut written = response(200, b"");
    let value = HeaderValue::from_bytes(b"caf\xe9").unwrap();
    written.headers_mut().insert("x-name", value);
    let outgoing = Outgoing::from(written);
    let (_, text) = outgoing
        .headers
        .iter()
        .find(|(name, _)| name == "x-name")
        .unwrap();
    assert_eq!(text, "caf\u{e9}");
}

#[test]
fn a_status_that_has_no_body_is_sent_without_one_and_the_rest_with_theirs() {
    for status in [204, 205, 304] {
        assert_eq!(Outgoing::from(response(status, b"")).body, None, "{status}");
    }
    for status in [200, 203, 206, 303, 404, 599] {
        let body = Outgoing::from(response(status, b"x")).body;
        assert_eq!(body.as_deref(), Some(&b"x"[..]), "{status}");
    }
}

#[test]
fn a_status_fetch_cannot_send_is_answered_500_alone() {
    for status in [100, 101, 103, 199, 600, 999] {
        let outgoing = Outgoing::from(response(status, b"x"));
        assert_eq!(outgoing.status, 500, "{status}");
        assert!(outgoing.headers.is_empty(), "{status}");
        assert_eq!(outgoing.body, None, "{status}");
    }
    assert_eq!(Outgoing::from(response(200, b"x")).status, 200);
    assert_eq!(Outgoing::from(response(599, b"x")).status, 599);
}

#[test]
fn its_debug_names_its_headers_and_measures_its_body() {
    let shown = format!("{:?}", Outgoing::from(response(200, b"token-1234")));
    assert_eq!(
        shown,
        r#"Outgoing { status: 200, headers: ["content-type", "set-cookie", "set-cookie"], body: Some(10) }"#
    );
    assert!(!shown.contains("a=1"));
}

#[test]
fn a_body_its_handler_packed_is_told_from_one_the_runtime_may_pack() {
    let mut response = Response::new(b"packed".to_vec());
    assert!(!Outgoing::from(response.clone()).is_packed());
    let gzip = http::HeaderValue::from_static("gzip");
    response.headers_mut().insert("content-encoding", gzip);
    assert!(Outgoing::from(response).is_packed());
}

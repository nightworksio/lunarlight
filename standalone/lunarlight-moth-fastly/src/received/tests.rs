use http::header::{ACCEPT, CONTENT_LENGTH, COOKIE};

use super::*;
use crate::testing::{Broken, received};

/// The headers a client sent, in the order it sent them: two cookies, a
/// type it accepts, and the length of its body.
fn sent() -> Vec<(HeaderName, HeaderValue)> {
    vec![
        (COOKIE, HeaderValue::from_static("a=1")),
        (ACCEPT, HeaderValue::from_static("text/plain")),
        (COOKIE, HeaderValue::from_static("b=2")),
        (CONTENT_LENGTH, HeaderValue::from_static("5")),
    ]
}

#[test]
fn a_request_is_its_method_its_url_its_version_its_headers_and_its_body() {
    let headers = sent();
    let received = Received {
        method: &Method::POST,
        url: "https://notes.example/notes/7?sort=new",
        version: Version::HTTP_2,
        headers: headers.iter().map(|(name, value)| (name, value)),
        client: Some("192.0.2.7".parse().unwrap()),
        body: Box::new(&b"hello"[..]),
    };
    let mut request = received.request().unwrap();
    assert_eq!(request.method(), Method::POST);
    assert_eq!(request.uri(), "https://notes.example/notes/7?sort=new");
    assert_eq!(request.uri().host(), Some("notes.example"));
    assert_eq!(request.uri().path(), "/notes/7");
    assert_eq!(request.uri().query(), Some("sort=new"));
    assert_eq!(request.version(), Version::HTTP_2);
    let cookies: Vec<&HeaderValue> = request.headers().get_all(COOKIE).iter().collect();
    assert_eq!(cookies, ["a=1", "b=2"]);
    assert_eq!(request.headers()[ACCEPT], "text/plain");
    assert_eq!(request.headers()[CONTENT_LENGTH], "5");
    assert_eq!(request.headers().len(), 4);
    let mut body = String::new();
    request.body_mut().read_to_string(&mut body).unwrap();
    assert_eq!(body, "hello");
    let peer = request.extensions().get::<Peer>().copied();
    assert_eq!(peer.map(Peer::subject).as_deref(), Some("192.0.2.7"));
}

/// Where the requests below are sent.
const URL: &str = "http://notes.example/";

#[test]
fn a_url_that_is_no_uri_is_refused() {
    for url in [
        "",
        "https://notes.example/a b",
        "https://notes.example/\u{7f}",
    ] {
        let received = Received {
            method: &Method::GET,
            url,
            version: Version::HTTP_11,
            headers: Vec::<(&HeaderName, &HeaderValue)>::new(),
            client: None,
            body: Box::new(Broken),
        };
        assert!(
            matches!(received.request(), Err(Unserved::Target)),
            "{url:?}"
        );
    }
}

#[test]
fn a_url_past_ascii_is_read_as_it_is() {
    // The `http` crate reads a character past ASCII in a path as the
    // clients that send one unencoded write it, as `httparse` does.
    let received = received(
        &Method::GET,
        "https://notes.example/caf\u{e9}",
        &[],
        &b""[..],
    );
    let request = received.request().ok().unwrap();
    assert_eq!(request.uri().path(), "/caf\u{e9}");
}

#[test]
fn a_request_is_made_with_none_of_its_body_read() {
    let headers = sent();
    let received = Received {
        client: Some("192.0.2.7".parse().unwrap()),
        ..received(&Method::POST, URL, &headers, Broken)
    };
    let request = received.request().unwrap();
    assert_eq!(request.method(), Method::POST);
    assert_eq!(request.uri(), URL);
    assert_eq!(request.headers()[ACCEPT], "text/plain");
    let peer = request.extensions().get::<Peer>().copied();
    assert_eq!(peer.map(Peer::subject).as_deref(), Some("192.0.2.7"));
}

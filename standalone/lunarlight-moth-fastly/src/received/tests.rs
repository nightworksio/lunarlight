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
    let request = received.request(None).unwrap();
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
    assert_eq!(*request.body(), Ok(b"hello".to_vec()));
    let peer = request.extensions().get::<Peer>().copied();
    assert_eq!(peer.map(Peer::subject).as_deref(), Some("192.0.2.7"));
}

/// Where the requests below are sent.
const URL: &str = "http://notes.example/";

/// The body of the request a `PUT` of `body` with [`sent`]'s headers is
/// made, for an application that reads at most `most` bytes of one.
fn handed(body: &[u8], most: Option<usize>) -> Vec<u8> {
    let headers = sent();
    let request = received(&Method::PUT, URL, &headers, body).request(most);
    request.unwrap().into_body().unwrap()
}

#[test]
fn its_body_is_read_as_far_as_the_application_reads_one() {
    assert_eq!(handed(b"hello world", Some(8)), b"hello wor");
    assert_eq!(handed(b"hello world", None), b"hello world");
    // Its `Content-Length` announces five bytes, which is more than four.
    assert_eq!(handed(b"hello", Some(4)), b"");
    assert_eq!(handed(b"hello", Some(5)), b"hello");
}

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
            matches!(received.request(None), Err(Unserved::Target)),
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
    let request = received.request(None).ok().unwrap();
    assert_eq!(request.uri().path(), "/caf\u{e9}");
}

#[test]
fn a_body_that_breaks_off_leaves_the_request_its_head() {
    let headers = sent();
    let received = Received {
        client: Some("192.0.2.7".parse().unwrap()),
        ..received(&Method::POST, URL, &headers, Broken)
    };
    let request = received.request(Some(16)).unwrap();
    assert_eq!(*request.body(), Err(Unread::Broken));
    assert_eq!(request.method(), Method::POST);
    assert_eq!(request.uri(), URL);
    assert_eq!(request.headers()[ACCEPT], "text/plain");
    let peer = request.extensions().get::<Peer>().copied();
    assert_eq!(peer.map(Peer::subject).as_deref(), Some("192.0.2.7"));
}

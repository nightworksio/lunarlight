use std::io;

use http::header::{ACCEPT, CONTENT_LENGTH, COOKIE};

use super::*;

/// A body that breaks off whenever it is read.
struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::ConnectionReset, "the client went away"))
    }
}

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
        body: &b"hello"[..],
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
    assert_eq!(request.body(), b"hello");
}

/// A request of `method` with the headers of `headers` and `body`.
fn received<'h>(
    method: &'h Method,
    headers: &'h [(HeaderName, HeaderValue)],
    body: &'h [u8],
) -> Received<'h, impl Iterator<Item = (&'h HeaderName, &'h HeaderValue)>, &'h [u8]> {
    Received {
        method,
        url: "http://notes.example/",
        version: Version::HTTP_11,
        headers: headers.iter().map(|(name, value)| (name, value)),
        body,
    }
}

#[test]
fn its_body_is_read_as_far_as_the_application_reads_one() {
    let headers = sent();
    let request = received(&Method::PUT, &headers, b"hello world").request(Some(8));
    assert_eq!(request.unwrap().body(), b"hello wor");
    let request = received(&Method::PUT, &headers, b"hello world").request(None);
    assert_eq!(request.unwrap().body(), b"hello world");
    // Its `Content-Length` announces five bytes, which is more than four.
    let request = received(&Method::PUT, &headers, b"hello").request(Some(4));
    assert_eq!(request.unwrap().body(), b"");
    let request = received(&Method::PUT, &headers, b"hello").request(Some(5));
    assert_eq!(request.unwrap().body(), b"hello");
}

#[test]
fn a_url_that_is_no_uri_is_refused() {
    for url in ["", "https://notes.example/a b", "https://notes.example/\u{e9}"] {
        let received = Received {
            method: &Method::GET,
            url,
            version: Version::HTTP_11,
            headers: Vec::<(&HeaderName, &HeaderValue)>::new(),
            body: Broken,
        };
        assert!(matches!(received.request(None), Err(Unserved::Target)), "{url:?}");
    }
}

#[test]
fn a_body_that_breaks_off_is_refused() {
    let received = Received {
        method: &Method::POST,
        url: "https://notes.example/notes",
        version: Version::HTTP_11,
        headers: Vec::<(&HeaderName, &HeaderValue)>::new(),
        body: Broken,
    };
    assert!(matches!(received.request(Some(16)), Err(Unserved::Body)));
}

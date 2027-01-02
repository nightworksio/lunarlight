use std::collections::BTreeMap;
use std::future::pending;

use http::header::AUTHORIZATION;
use lunarlight_http::multipart::{Boundary, Limits, Multipart};
use lunarlight_testkit::answered;

use super::*;
use crate::{App, Body};

/// A host of an application that answers a `POST` to `/echo` with its
/// body, and never answers a `GET` of `/never`.
fn host() -> TestHost<()> {
    let echo = |body: Body| async move { body.into_vec() };
    let app = App::new(()).post("/echo", echo).unwrap();
    let app = app.get("/never", pending::<&'static str>).unwrap();
    answered(TestHost::start(app)).unwrap().unwrap()
}

/// Each header of `request`, by its name, in the order of the names.
fn headers(request: &Request<Vec<u8>>) -> Vec<(&str, &str)> {
    let headers = request.headers().iter();
    let mut said: Vec<_> = headers
        .map(|(name, value)| (name.as_str(), value.to_str().unwrap()))
        .collect();
    said.sort_unstable();
    said
}

/// The target of `request`, as it is written.
fn target(request: &Request<Vec<u8>>) -> String {
    request.uri().to_string()
}

#[test]
fn a_request_is_written_with_its_method_its_path_and_where_it_is_sent() {
    let host = host();
    for (request, method) in [
        (host.get("/a"), Method::GET),
        (host.post("/a"), Method::POST),
        (host.put("/a"), Method::PUT),
        (host.patch("/a"), Method::PATCH),
        (host.delete("/a"), Method::DELETE),
        (host.request(Method::OPTIONS, "/a"), Method::OPTIONS),
    ] {
        let request = request.written().unwrap();
        assert_eq!(request.method(), method);
        assert_eq!(target(&request), "/a");
        assert_eq!(headers(&request), [("host", "localhost")]);
        assert_eq!(request.body(), b"");
    }
    let elsewhere = host.get("/").header("host", "notes.example");
    assert_eq!(
        headers(&elsewhere.written().unwrap()),
        [("host", "notes.example")]
    );
}

#[test]
fn a_path_that_is_no_target_is_not_sent() {
    let host = host();
    for none in [
        "",
        "a",
        "notes.example/a",
        "http://notes.example/a",
        "/a b",
        "/a\n",
    ] {
        let refused = host.get(none).written().err();
        assert_eq!(refused, Some(AskError::Target), "{none:?}");
    }
    assert_eq!(
        host.get("/a b").query("c", "d").written().err(),
        Some(AskError::Target)
    );
}

#[test]
fn each_pair_of_a_query_is_percent_encoded_and_parted_by_an_ampersand() {
    let host = host();
    let written = |request: TestRequest<'_, (), crate::Unheld>| target(&request.written().unwrap());
    assert_eq!(written(host.get("/find")), "/find");
    assert_eq!(written(host.get("/find").query("a", "1")), "/find?a=1");
    let asked = host
        .get("/find")
        .query("a b", "c&d=\u{e9}+")
        .query("x", "")
        .query("a b", "~*");
    assert_eq!(
        written(asked),
        "/find?a%20b=c%26d%3D%C3%A9%2B&x=&a%20b=%7E*"
    );
}

#[test]
fn a_header_is_added_each_time_it_is_given() {
    let host = host();
    let request = host
        .get("/a")
        .header("accept", "text/plain")
        .header("Accept", "text/html");
    let request = request.header("x-empty", "").written().unwrap();
    assert_eq!(
        headers(&request),
        [
            ("accept", "text/html"),
            ("accept", "text/plain"),
            ("host", "localhost"),
            ("x-empty", ""),
        ]
    );
}

#[test]
fn a_header_that_cannot_be_written_is_told_when_the_request_is_sent() {
    let host = host();
    for (name, value) in [
        ("bad name", "a"),
        ("", "a"),
        ("x-a", "a\nb"),
        ("x-a", "a\0"),
    ] {
        let refused = host.get("/a").header(name, value).written().err();
        assert_eq!(refused, Some(AskError::Header), "{name:?}: {value:?}");
    }
    // The first part that cannot be written is the one told.
    let first = host
        .post("/a")
        .header("bad name", "a")
        .file("f", "a.txt", "text/\nplain", "x");
    assert_eq!(first.answer().err(), Some(AskError::Header));
    let first = host
        .post("/a")
        .file("f", "a.txt", "text/\nplain", "x")
        .header("bad name", "a");
    assert_eq!(first.answer().err(), Some(AskError::Part));
}

#[test]
fn a_body_is_sent_as_the_media_type_it_is_said_to_be() {
    let host = host();
    let request = host.post("/a").body("text/csv", "a,b").written().unwrap();
    assert_eq!(request.body(), b"a,b");
    assert_eq!(
        headers(&request),
        [("content-type", "text/csv"), ("host", "localhost")]
    );
    // A second body takes the place of the first, and of a form's parts.
    let request = host.post("/a").body("text/csv", "a,b").part("a", "1");
    let request = request.body("text/plain", b"x".to_vec()).written().unwrap();
    assert_eq!(request.body(), b"x");
    assert_eq!(
        headers(&request),
        [("content-type", "text/plain"), ("host", "localhost")]
    );
    let refused = host.post("/a").body("text/\nplain", "x").written().err();
    assert_eq!(refused, Some(AskError::Header));
}

#[test]
fn a_value_is_sent_as_json() {
    let host = host();
    let note = BTreeMap::from([("title", "milk"), ("tag", "a\"b")]);
    let request = host.post("/a").json(&note).written().unwrap();
    assert_eq!(request.body(), br#"{"tag":"a\"b","title":"milk"}"#);
    assert_eq!(
        headers(&request),
        [("content-type", "application/json"), ("host", "localhost")]
    );
    // A map whose keys are no strings is no JSON object.
    let keyed = BTreeMap::from([((1, 2), 3)]);
    let refused = host.post("/a").json(&keyed);
    assert_eq!(refused.body, b"");
    assert!(refused.headers.is_empty(), "{:?}", refused.headers);
    assert_eq!(refused.written().err(), Some(AskError::Json));
}

#[test]
fn fields_are_sent_as_a_form_writes_them() {
    let host = host();
    let fields = [("title", "milk & eggs"), ("sum", "1+1=2"), ("r\u{e9}", "")];
    let request = host.post("/a").form(&fields).written().unwrap();
    assert_eq!(
        request.body(),
        b"title=milk%20%26%20eggs&sum=1%2B1%3D2&r%C3%A9="
    );
    assert_eq!(
        headers(&request),
        [
            ("content-type", "application/x-www-form-urlencoded"),
            ("host", "localhost"),
        ]
    );
    let none = host.post("/a").form(&[]).written().unwrap();
    assert_eq!(none.body(), b"");
    assert_eq!(
        none.headers()[CONTENT_TYPE],
        "application/x-www-form-urlencoded"
    );
}

#[test]
fn parts_are_sent_as_a_form_posted_in_parts() {
    let host = host();
    let request = host
        .post("/a")
        .header("content-type", "text/plain")
        .part("title", "a");
    let request = request.file("doc", "r\"1\".txt", "text/plain", "x\r\ny");
    let request = request.written().unwrap();
    assert_eq!(
        headers(&request),
        [
            ("content-type", "multipart/form-data; boundary=moth-test-0"),
            ("host", "localhost"),
        ]
    );
    let body = "--moth-test-0\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\na\r\n\
                --moth-test-0\r\nContent-Disposition: form-data; name=\"doc\"; \
                filename=\"r%221%22.txt\"\r\nContent-Type: text/plain\r\n\r\nx\r\ny\r\n\
                --moth-test-0--\r\n";
    assert_eq!(String::from_utf8_lossy(request.body()), body);
}

#[test]
fn parts_written_are_read_back_as_they_were_given() {
    let host = host();
    let request = host.post("/a").part("a \"quoted\"\r\nname", "one");
    let request = request.file(
        "doc",
        "two\nlines \"q\".txt",
        "image/png",
        vec![0, 255, 13, 10],
    );
    let request = request.part("empty", "").written().unwrap();
    let boundary = Boundary::new("moth-test-0").unwrap();
    let form = Multipart::read(request.body(), &boundary, Limits::new()).unwrap();
    let read: Vec<_> = form
        .parts()
        .iter()
        .map(|part| (part.name(), part.file_name(), part.content()))
        .collect();
    assert_eq!(
        read,
        [
            ("a \"quoted\"\r\nname", None, b"one".as_slice()),
            (
                "doc",
                Some("two\nlines \"q\".txt"),
                [0, 255, 13, 10].as_slice()
            ),
            ("empty", None, b"".as_slice()),
        ]
    );
    assert_eq!(form.parts()[1].content_type(), Some("image/png"));
    assert_eq!(form.parts()[0].content_type(), None);
}

#[test]
fn the_boundary_is_one_no_part_holds_a_line_of() {
    let field = |content: &str| Field {
        name: "a".to_owned(),
        file: None,
        content: content.as_bytes().to_vec(),
    };
    assert_eq!(boundary(&[]), "moth-test-0");
    assert_eq!(boundary(&[field("moth-test-0")]), "moth-test-0");
    assert_eq!(boundary(&[field("-moth-test-0")]), "moth-test-0");
    assert_eq!(boundary(&[field("--moth-test-")]), "moth-test-0");
    assert_eq!(boundary(&[field("--moth-test-0")]), "moth-test-1");
    assert_eq!(
        boundary(&[field("a\r\n--moth-test-0--\r\n")]),
        "moth-test-1"
    );
    let both = [field("x"), field("--moth-test-1 --moth-test-0")];
    assert_eq!(boundary(&both), "moth-test-2");
    let apart = [
        field("--moth-test-0"),
        field("--moth-test-1"),
        field("--moth-test-3"),
    ];
    assert_eq!(boundary(&apart), "moth-test-2");
    // The body is written with the boundary that was found.
    let host = host();
    let request = host
        .post("/a")
        .part("a", "--moth-test-0")
        .written()
        .unwrap();
    assert_eq!(
        request.headers()[CONTENT_TYPE],
        "multipart/form-data; boundary=moth-test-1"
    );
    assert!(
        request
            .body()
            .ends_with(b"\r\n--moth-test-0\r\n--moth-test-1--\r\n")
    );
}

#[test]
fn a_file_whose_media_type_would_start_a_line_is_not_sent() {
    let host = host();
    for none in ["text/plain\r\nX-Injected: 1", "text/\nplain", "a\0", "\t"] {
        let refused = host
            .post("/a")
            .file("f", "a.txt", none, "x")
            .written()
            .err();
        assert_eq!(refused, Some(AskError::Part), "{none:?}");
    }
    assert!(
        host.post("/a")
            .file("f", "a.txt", "text/plain; a=b", "x")
            .written()
            .is_ok()
    );
}

/// An actor known by a token.
struct Token(&'static str);

impl Actor for Token {
    fn signs(&self, headers: &mut HeaderMap) {
        headers.insert(AUTHORIZATION, HeaderValue::from_static(self.0));
    }
}

#[test]
fn a_request_made_as_an_actor_carries_what_says_so() {
    let host = host();
    let request = host.get("/a").acting(&Token("Bearer hunter2"));
    assert_eq!(
        format!("{request:?}"),
        "TestRequest { method: GET, path: \"/a\", .. }"
    );
    let boxed: Box<dyn Actor> = Box::new(Token("Bearer other"));
    let request = request.acting(&*boxed).written().unwrap();
    assert_eq!(
        headers(&request),
        [("authorization", "Bearer other"), ("host", "localhost")]
    );
}

#[test]
fn a_request_is_answered_at_once_or_when_the_application_answers() {
    let host = host();
    let answer = host
        .post("/echo")
        .body("text/plain", "hi")
        .answer()
        .unwrap();
    assert_eq!(
        (
            answer.response().status(),
            answer.response().body().as_slice()
        ),
        (http::StatusCode::OK, b"hi".as_slice())
    );
    let sent = answered(host.post("/echo").body("text/plain", "ho").send())
        .unwrap()
        .unwrap();
    assert_eq!(sent.response().body(), b"ho");
    let missing = host.get("/nowhere").answer().unwrap();
    assert_eq!(missing.response().status(), 404);
}

#[cfg(feature = "sse")]
#[test]
fn a_stream_asked_of_an_application_that_does_not_answer_is_not_opened() {
    let host = host();
    assert_eq!(host.get("/never").opened().err(), Some(AskError::Waits));
    assert_eq!(host.get("nowhere").opened().err(), Some(AskError::Target));
}

#[test]
fn a_request_that_is_not_answered_says_why() {
    let host = host();
    assert_eq!(host.get("/never").answer().err(), Some(AskError::Waits));
    assert_eq!(host.get("nowhere").answer().err(), Some(AskError::Target));
    let unasked = answered(host.get("nowhere").send()).unwrap().err();
    assert_eq!(unasked, Some(AskError::Target));
    for (unasked, kind, sentence) in [
        (
            AskError::Target,
            "target",
            "a test's request is for a path that is no target of a request",
        ),
        (
            AskError::Header,
            "header",
            "a test's request has a header that cannot be written",
        ),
        (
            AskError::Json,
            "json",
            "a test's request has a body that cannot be written as JSON",
        ),
        (
            AskError::Part,
            "part",
            "a test's request has a file whose media type cannot be written",
        ),
        (
            AskError::Waits,
            "waits",
            "the application did not answer a test's request at once",
        ),
    ] {
        assert_eq!(unasked.kind(), kind);
        assert_eq!(unasked.to_string(), sentence);
    }
}

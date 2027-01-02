use http::header::{HeaderMap, HeaderValue};
use http::uri::Scheme;
use lunarlight_secret::{Secret, SecretText};

use super::*;
use crate::testing::a_credential;

/// Headers as a test writes them, each a name and its value's bytes.
type Written<'a> = &'a [(&'a str, &'a [u8])];

/// A request a server received at `uri` with `headers`.
fn received(method: &str, uri: &str, headers: Written<'_>) -> http::Request<Vec<u8>> {
    let mut request = http::Request::new(b"user=a&password=b".to_vec());
    *request.method_mut() = http::Method::from_bytes(method.as_bytes()).unwrap();
    *request.uri_mut() = uri.parse().unwrap();
    for (name, value) in headers {
        let name = HeaderName::from_bytes(name.as_bytes()).unwrap();
        let value = HeaderValue::from_bytes(value).unwrap();
        request.headers_mut().append(name, value);
    }
    request
}

/// What converting `request`, received on an `https` connection, is
/// refused as.
fn refused(request: http::Request<Vec<u8>>) -> ConversionError {
    Request::from_http(request, &Scheme::HTTPS, &ShownHeaders::STANDARD).unwrap_err()
}

/// The URL a request with `uri` and `headers`, received on an `https`
/// connection, was received at.
fn url_of(uri: &str, headers: Written<'_>) -> String {
    let request = Request::from_http(
        received("GET", uri, headers),
        &Scheme::HTTPS,
        &ShownHeaders::STANDARD,
    )
    .unwrap();
    request.url.expose().to_string()
}

#[test]
fn a_request_received_is_put_together_from_its_target_its_host_and_its_connection() {
    let request = received(
        "POST",
        "/notes/1?token=t",
        &[
            ("host", b"Notes.example:8443"),
            ("content-type", b"application/json"),
            ("authorization", b"Bearer abc"),
        ],
    );
    let request = Request::from_http(request, &Scheme::HTTP, &ShownHeaders::STANDARD).unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "http://Notes.example:8443/notes/1?token=t"
    );
    assert_eq!(request.body, b"user=a&password=b");
    assert!(request.sealed);
    assert_eq!(request.most, None);
    assert!(!request.repeatable);
    assert_eq!(request.addresses, None);
    assert_eq!(request.connect, None);
    let shown: Vec<(String, String)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.redacted()))
        .collect();
    assert_eq!(
        shown[1],
        ("content-type".to_owned(), "application/json".to_owned())
    );
    assert_ne!(shown[2].1, "Bearer abc");
    assert_eq!(
        request
            .headers
            .get("Authorization")
            .map(|value| value.expose().to_string()),
        Some("Bearer abc".to_owned())
    );
}

#[test]
fn a_url_received_shows_its_origin_and_holds_the_rest_as_a_secret() {
    let request = received("GET", "/a?token=t", &[("host", b"notes.example")]);
    let request = Request::from_http(request, &Scheme::HTTPS, &ShownHeaders::STANDARD).unwrap();
    assert_eq!(
        request.url.redacted(),
        "https://notes.example[REDACTED:the target of a request received]"
    );
}

#[test]
fn the_target_s_own_scheme_and_authority_come_before_the_connection_s() {
    assert_eq!(
        url_of("http://notes.example/a", &[]),
        "http://notes.example/a"
    );
    assert_eq!(
        url_of("HTTP://Notes.example:80/a", &[("host", b"notes.example")]),
        "http://Notes.example:80/a"
    );
    assert_eq!(
        url_of("https://notes.example", &[]),
        "https://notes.example/"
    );
    assert_eq!(
        url_of("/", &[("host", b"[::1]:8471")]),
        "https://[::1]:8471/"
    );
}

#[test]
fn a_request_that_names_no_one_host_is_refused() {
    let cases: [(&str, Written<'_>); 10] = [
        ("/a", &[]),
        ("/a", &[("host", b"a.example"), ("host", b"a.example")]),
        ("https://a.example/a", &[("host", b"b.example")]),
        ("https://a.example/a", &[("host", b"a.example:8443")]),
        ("/a", &[("host", b"")]),
        ("/a", &[("host", b"a.example:")]),
        ("/a", &[("host", b"a.example/b")]),
        ("/a", &[("host", b"a.example?b")]),
        ("/a", &[("host", b"a b")]),
        ("/a", &[("host", b"caf\xe9.example")]),
    ];
    for (uri, headers) in cases {
        assert_eq!(
            refused(received("GET", uri, headers)),
            ConversionError::Host,
            "{uri}"
        );
    }
    let hash = received("GET", "/a", &[("host", b"a.example#b")]);
    assert_eq!(refused(hash), ConversionError::Host);
    let unread = received("GET", "/a", &[("host", b"a.example\\b")]);
    assert_eq!(refused(unread), ConversionError::Host);
}

#[test]
fn a_login_in_the_host_or_the_target_is_refused() {
    let in_host = received("GET", "/a", &[("host", b"user@a.example")]);
    assert_eq!(refused(in_host), ConversionError::Login);
    let in_target = received("GET", "https://user@a.example/a", &[]);
    assert_eq!(refused(in_target), ConversionError::Login);
    let beside = received("GET", "https://a.example/a", &[("host", b"u@a.example")]);
    assert_eq!(refused(beside), ConversionError::Login);
}

#[test]
fn a_target_that_is_no_path_or_a_scheme_that_is_not_http_s_is_refused() {
    assert_eq!(
        refused(received("GET", "*", &[("host", b"a.example")])),
        ConversionError::Target
    );
    let authority = received("GET", "a.example:443", &[("host", b"a.example:443")]);
    assert_eq!(refused(authority), ConversionError::Target);
    let ftp = received("GET", "ftp://a.example/a", &[]);
    assert_eq!(refused(ftp), ConversionError::Target);
    let request = received("GET", "/a", &[("host", b"a.example")]);
    let scheme = Scheme::try_from("ws").unwrap();
    assert_eq!(
        Request::from_http(request, &scheme, &ShownHeaders::STANDARD).unwrap_err(),
        ConversionError::Target
    );
}

#[test]
fn a_method_this_crate_does_not_name_is_refused_as_written() {
    for method in ["OPTIONS", "CONNECT", "TRACE", "get", "PROPFIND"] {
        let request = received(method, "/a", &[("host", b"a.example")]);
        assert_eq!(refused(request), ConversionError::Method, "{method}");
    }
    for (method, named) in [
        ("GET", Method::Get),
        ("HEAD", Method::Head),
        ("POST", Method::Post),
        ("PUT", Method::Put),
        ("PATCH", Method::Patch),
        ("DELETE", Method::Delete),
    ] {
        let request = received(method, "/a", &[("host", b"a.example")]);
        let request = Request::from_http(request, &Scheme::HTTPS, &ShownHeaders::STANDARD).unwrap();
        assert_eq!(request.method, named);
        assert_eq!(http::Method::from(named).as_str(), method);
    }
}

#[test]
fn a_value_past_ascii_is_read_as_its_bytes_and_written_back_as_them() {
    let mut map = HeaderMap::new();
    map.append("x-note", HeaderValue::from_bytes(b"caf\xe9 \x80").unwrap());
    map.append("content-type", HeaderValue::from_static("text/plain"));
    let headers = Headers::from(&map);
    let note = headers
        .get("x-note")
        .map(|value| value.expose().to_string());
    assert_eq!(note.as_deref(), Some("caf\u{e9} \u{80}"));
    let response = Response::new(200, headers, "");
    let sent = response.expose_http().unwrap();
    assert_eq!(sent.headers()["x-note"].as_bytes(), b"caf\xe9 \x80");
}

#[test]
fn a_request_goes_across_with_its_method_url_headers_and_body() {
    let token = a_credential();
    let request = Request::new(
        Method::Put,
        SecretText::plain("https://api.example/notes/1?x=1"),
    )
    .header("Accept", SecretText::plain("application/json"))
    .header(
        "Authorization",
        SecretText::secret(Secret::new(token.clone())),
    )
    .header("accept", SecretText::plain("text/plain"))
    .body("{}");
    let sent = request.expose_http().unwrap();
    assert_eq!(sent.method(), http::Method::PUT);
    assert_eq!(sent.uri(), "https://api.example/notes/1?x=1");
    assert_eq!(sent.body(), b"{}");
    let accepted: Vec<&[u8]> = sent
        .headers()
        .get_all("accept")
        .iter()
        .map(HeaderValue::as_bytes)
        .collect();
    assert_eq!(accepted, [&b"application/json"[..], b"text/plain"]);
    let authorization = &sent.headers()["authorization"];
    assert_eq!(authorization.as_bytes(), token.as_bytes());
    assert!(authorization.is_sensitive());
    assert!(!sent.headers()["accept"].is_sensitive());
    assert!(!format!("{sent:?}").contains(&token));
}

#[test]
fn a_request_no_client_sends_does_not_go_across() {
    let unwritable = Request::new(Method::Get, SecretText::plain("https://a.example/"))
        .header("Accept", SecretText::plain("text/html "));
    let fault = unwritable.expose_http().unwrap_err();
    assert_eq!(
        (fault.kind(), fault),
        (
            "value",
            ConversionError::Header(HeaderError::new(HeaderKind::Value, 9))
        )
    );
    let past_ascii = Request::new(Method::Get, SecretText::plain("https://a.example/"));
    let mut past_ascii = past_ascii;
    past_ascii.headers = Headers::received([("X-Note", "caf\u{e9}")]);
    assert_eq!(past_ascii.expose_http().unwrap_err().kind(), "value");
    let login = Request::new(Method::Get, SecretText::plain("https://u:p@a.example/"));
    assert_eq!(login.expose_http().unwrap_err(), ConversionError::Login);
    for url in [
        "ftp://a.example/",
        "/relative",
        "https://a.example/a b",
        "https://a.example:x/",
    ] {
        let request = Request::new(Method::Get, SecretText::plain(url));
        assert_eq!(
            request.expose_http().unwrap_err(),
            ConversionError::Target,
            "{url}"
        );
    }
}

#[test]
fn a_response_goes_across_with_its_status_headers_and_body() {
    let token = a_credential();
    let headers = Headers::received([
        ("Content-Type", "application/json".to_owned()),
        ("Set-Cookie", format!("session={token}")),
    ]);
    let sent = Response::new(201, headers, "{}").expose_http().unwrap();
    assert_eq!(sent.status(), StatusCode::CREATED);
    assert_eq!(sent.body(), b"{}");
    assert!(sent.headers()["set-cookie"].is_sensitive());
    assert!(!sent.headers()["content-type"].is_sensitive());
    assert!(!format!("{sent:?}").contains(&token));
}

#[test]
fn a_response_that_cannot_go_across_says_why() {
    for status in [0, 99, 1000] {
        let response = Response::new(status, Headers::new(), "");
        assert_eq!(
            response.expose_http().unwrap_err(),
            ConversionError::Status,
            "{status}"
        );
    }
    let mut refused = Headers::new();
    refused.add("X Y", SecretText::plain("a"));
    let fault = Response::new(200, refused, "").expose_http().unwrap_err();
    assert_eq!(
        fault,
        ConversionError::Header(HeaderError::new(HeaderKind::Name, 1))
    );
    let malformed = Headers::received([("X-Note", " a")]);
    let fault = Response::new(200, malformed, "").expose_http().unwrap_err();
    assert_eq!(
        fault,
        ConversionError::Header(HeaderError::new(HeaderKind::Value, 0))
    );
    let wide = Headers::received([("X-Note", "a\u{e9}\u{65e5}")]);
    let fault = Response::new(200, wide, "").expose_http().unwrap_err();
    assert_eq!(
        fault,
        ConversionError::Header(HeaderError::new(HeaderKind::Value, 3))
    );
    let cut = Response::new(200, Headers::new(), "[1]").within(2);
    assert_eq!(
        cut.expose_http().unwrap_err(),
        ConversionError::Body(TooLong::new(2))
    );
}

#[test]
fn a_response_answered_comes_across_whole() {
    let mut answered = http::Response::new(bytes_of("{}"));
    *answered.status_mut() = StatusCode::NOT_FOUND;
    answered
        .headers_mut()
        .append("retry-after", HeaderValue::from_static("5"));
    let response = Response::from(answered);
    assert_eq!(response.status, 404);
    assert_eq!(response.body.as_deref(), Some(&b"{}"[..]));
    assert_eq!(
        response
            .headers
            .get("Retry-After")
            .map(SecretText::redacted),
        Some("5".to_owned())
    );
}

/// A body as a server or a client hands one over.
fn bytes_of(text: &str) -> String {
    text.to_owned()
}

#[test]
fn each_refusal_is_named_and_says_its_rule_without_what_was_written() {
    let header = HeaderError::new(HeaderKind::Name, 2);
    let kinds = [
        (ConversionError::Method, "method", "none of GET"),
        (ConversionError::Target, "target", "no path from the root"),
        (ConversionError::Host, "host", "no one host"),
        (ConversionError::Login, "login", "carries a login"),
        (ConversionError::Header(header.clone()), "name", "at byte 2"),
        (ConversionError::Status, "status", "from 100 to 999"),
        (
            ConversionError::Body(TooLong::new(16)),
            "body",
            "longer than was read, which is 16 bytes, so it has none",
        ),
    ];
    for (error, kind, said) in kinds {
        assert_eq!(error.kind(), kind);
        assert!(error.to_string().contains(said), "{error}");
    }
    assert_eq!(
        ConversionError::Header(header.clone()).to_string(),
        header.to_string()
    );
}

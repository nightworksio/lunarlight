use lunarlight_testkit::pairs;

use super::*;

/// The headers the tests' runtime writes itself.
const CLIENT: HeaderName = HeaderName::from_static("x-runtime-client");
const SCHEME: HeaderName = HeaderName::from_static("x-runtime-scheme");

/// A request for `url`, as Fetch hands one over, with `headers`.
fn fetched(url: &str, headers: &[(&str, &str)]) -> Received {
    let received = Received::of("GET", Target::Url(url.to_owned()));
    pairs(headers)
        .into_iter()
        .fold(received, |received, (name, value)| {
            received.text(name, &value)
        })
}

/// A request sent over `scheme` to `authority`, for `path`, as `wasi:http`
/// hands one over.
fn parted(scheme: Option<&str>, authority: Option<&str>, path: Option<&str>) -> Received {
    let owned = |text: Option<&str>| text.map(str::to_owned);
    let target = Target::Parts {
        scheme: owned(scheme),
        authority: owned(authority),
        path_and_query: owned(path),
    };
    Received::of("GET", target)
}

/// The head of `received` where no header's word is taken.
fn head(received: Received) -> Result<Parts, HandoverError> {
    received.head(&TrustedHeaders::none())
}

#[test]
fn a_url_a_method_and_headers_are_the_request_in_their_order() {
    let mut received = fetched(
        "https://notes.example/notes/7?draft=1",
        &[("accept", "text/plain"), ("x-tag", "one"), ("x-tag", "two")],
    );
    received.method = "PATCH".to_owned();
    let parts = head(received).unwrap();
    assert_eq!(parts.method, Method::PATCH);
    assert_eq!(parts.uri, "https://notes.example/notes/7?draft=1");
    assert_eq!(parts.version, http::Version::HTTP_11);
    assert_eq!(parts.headers["accept"], "text/plain");
    let tags: Vec<_> = parts.headers.get_all("x-tag").iter().collect();
    assert_eq!(tags, ["one", "two"]);
}

#[test]
fn the_parts_of_a_target_are_put_together_where_each_is_named() {
    let whole = parted(Some("https"), Some("notes.example"), Some("/a?b=c"));
    assert_eq!(head(whole).unwrap().uri, "https://notes.example/a?b=c");
    for (scheme, authority) in [
        (None, Some("notes.example")),
        (Some("https"), None),
        (Some("https"), Some("")),
        (None, None),
    ] {
        let parts = head(parted(scheme, authority, Some("/a?b=c"))).unwrap();
        assert_eq!(parts.uri, "/a?b=c", "{scheme:?} {authority:?}");
    }
    for missing in [None, Some("")] {
        let parts = head(parted(Some("https"), Some("notes.example"), missing)).unwrap();
        assert_eq!(parts.uri, "https://notes.example/");
    }
    assert_eq!(head(parted(None, None, Some("*"))).unwrap().uri, "*");
    assert_eq!(head(parted(None, None, Some("?q=1"))).unwrap().uri, "/?q=1");
}

#[test]
fn a_url_of_a_path_alone_is_that_path() {
    let parts = head(fetched("/notes?draft=1", &[])).unwrap();
    assert_eq!(parts.uri, "/notes?draft=1");
    assert!(!parts.headers.contains_key(HOST));
}

#[test]
fn a_method_of_the_request_s_own_is_kept_as_it_is_written() {
    let received = Received::of("PURGE", Target::Url("https://notes.example/".to_owned()));
    assert_eq!(head(received).unwrap().method.as_str(), "PURGE");
}

#[test]
fn a_request_without_a_host_gains_one_of_where_it_was_sent() {
    for received in [
        fetched("https://notes.example:8443/", &[]),
        parted(Some("https"), Some("notes.example:8443"), None),
        parted(None, Some("notes.example:8443"), None),
        fetched("https://me:hunter2@notes.example:8443/", &[]),
    ] {
        let parts = head(received).unwrap();
        let hosts: Vec<_> = parts.headers.get_all(HOST).iter().collect();
        assert_eq!(hosts, ["notes.example:8443"]);
    }
    let named = fetched("https://notes.example/", &[("Host", "other.example")]);
    let parts = head(named).unwrap();
    let hosts: Vec<_> = parts.headers.get_all(HOST).iter().collect();
    assert_eq!(hosts, ["other.example"]);
}

#[test]
fn each_character_of_a_text_is_the_byte_of_its_own_number() {
    let parts = head(fetched("/", &[("x-name", "caf\u{e9}")])).unwrap();
    assert_eq!(parts.headers["x-name"].as_bytes(), b"caf\xe9");
    let bytes = Received::of("GET", Target::Url("/".to_owned())).field("x-name", b"caf\xe9");
    assert_eq!(
        head(bytes).unwrap().headers["x-name"].as_bytes(),
        b"caf\xe9"
    );
}

#[test]
fn a_credential_is_marked_sensitive_and_so_is_what_is_handed_over_as_one() {
    let received = fetched(
        "/",
        &[
            ("Authorization", "Bearer t"),
            ("proxy-authorization", "Basic t"),
            ("cookie", "a=1"),
            ("accept", "text/plain"),
        ],
    );
    let headers = head(received.secret_field("x-token", b"t"))
        .unwrap()
        .headers;
    for secret in ["authorization", "proxy-authorization", "cookie", "x-token"] {
        assert!(headers[secret].is_sensitive(), "{secret}");
    }
    assert!(!headers["accept"].is_sensitive());
}

#[test]
fn no_header_s_word_on_the_client_is_taken_unless_it_is_named() {
    let forged = [
        ("x-runtime-client", "192.0.2.7"),
        ("x-runtime-scheme", "https"),
        ("x-forwarded-for", "192.0.2.7"),
        ("x-forwarded-proto", "https"),
        ("forwarded", "for=192.0.2.7;proto=https"),
        ("cf-connecting-ip", "192.0.2.7"),
        ("x-real-ip", "192.0.2.7"),
    ];
    for trusted in [TrustedHeaders::none(), TrustedHeaders::default()] {
        let parts = fetched("http://notes.example/", &forged)
            .head(&trusted)
            .unwrap();
        assert_eq!(Peer::of(&parts), None);
        assert_eq!(parts.extensions.get::<Encrypted>(), None);
        assert_eq!(parts.uri.scheme(), Some(&Scheme::HTTP));
    }
}

#[test]
fn a_client_is_the_one_a_named_header_says_or_else_the_runtime() {
    let trusted = TrustedHeaders::none().client(CLIENT);
    let beside: IpAddr = "198.51.100.1".parse().unwrap();
    let subject = |received: Received, trusted: &TrustedHeaders| {
        Peer::subject_of(&received.head(trusted).unwrap())
    };
    let named = || fetched("/", &[("x-runtime-client", "192.0.2.7:52341")]);
    assert_eq!(subject(named(), &trusted).as_deref(), Some("192.0.2.7"));
    let both = named().client_at(beside);
    assert_eq!(subject(both, &trusted).as_deref(), Some("192.0.2.7"));
    let both = named().client_at(beside);
    let untrusting = TrustedHeaders::none();
    assert_eq!(subject(both, &untrusting).as_deref(), Some("198.51.100.1"));
    // One that is missing, says no address, or is sent twice names nobody.
    for headers in [
        &[][..],
        &[("x-runtime-client", "somewhere.example")],
        &[
            ("x-runtime-client", "192.0.2.7"),
            ("x-runtime-client", "192.0.2.8"),
        ],
    ] {
        assert_eq!(subject(fetched("/", headers), &trusted), None);
        let said = fetched("/", headers).client_at(beside);
        assert_eq!(subject(said, &trusted).as_deref(), Some("198.51.100.1"));
    }
}

#[test]
fn a_named_header_s_scheme_is_the_request_s_and_https_says_it_is_encrypted() {
    let trusted = TrustedHeaders::none().scheme(SCHEME);
    let read = |url: &str, said: &[&str]| {
        let headers: Vec<_> = said
            .iter()
            .map(|said| ("x-runtime-scheme", *said))
            .collect();
        let parts = fetched(url, &headers).head(&trusted).unwrap();
        let encrypted = parts.extensions.get::<Encrypted>().is_some();
        (parts.uri.to_string(), encrypted)
    };
    let http = "http://notes.example/".to_owned();
    let https = "https://notes.example/".to_owned();
    assert_eq!(read(&http, &["https"]), (https.clone(), true));
    assert_eq!(read(&http, &[" HTTPS "]), (https.clone(), true));
    assert_eq!(read(&https, &["http"]), (http.clone(), false));
    // What says neither of the two is not read, and the URL's own scheme says
    // nothing of the client's connection.
    for said in [&[][..], &["wss"], &["https, http"], &["https", "https"]] {
        assert_eq!(read(&http, said), (http.clone(), false), "{said:?}");
        assert_eq!(read(&https, said), (https.clone(), false), "{said:?}");
    }
    assert_eq!(read("/a", &["https"]), ("/a".to_owned(), true));
}

#[test]
fn what_cannot_be_held_is_refused_by_what_is_wrong_and_quotes_none_of_it() {
    let url = |method: &str, url: &str| Received::of(method, Target::Url(url.to_owned()));
    for (received, refused) in [
        (url("GE T", "/"), HandoverError::Method),
        (url("GET", "https://notes example/"), HandoverError::Target),
        (url("GET", "notes.example"), HandoverError::Target),
        (parted(None, None, Some("/a b")), HandoverError::Target),
        (parted(None, None, Some("a")), HandoverError::Target),
        (parted(Some("no scheme"), None, None), HandoverError::Target),
        (parted(None, Some("a b"), None), HandoverError::Target),
        (parted(None, Some("a\nb"), None), HandoverError::Target),
        (fetched("/", &[("x name", "one")]), HandoverError::Field),
        (fetched("/", &[("x-name", "\u{100}")]), HandoverError::Field),
        (
            fetched("/", &[("x-name", "one\ntwo")]),
            HandoverError::Field,
        ),
    ] {
        let shown = format!("{:?}", received.target);
        assert_eq!(head(received).err(), Some(refused), "{shown}");
    }
    for (refused, kind, said) in [
        (
            HandoverError::Method,
            "method",
            "the request's method is no token",
        ),
        (
            HandoverError::Target,
            "target",
            "where the request was sent is no URI",
        ),
        (
            HandoverError::Field,
            "field",
            "a header of the request cannot be held as one",
        ),
    ] {
        assert_eq!(refused.kind(), kind);
        assert_eq!(refused.to_string(), said);
    }
}

#[test]
fn a_request_shows_its_method_and_the_names_of_its_headers_alone() {
    let received = fetched("/?token=tok-4f9a", &[("x-token", "tok-4f9a")]);
    assert_eq!(
        format!("{received:?}"),
        "Received { method: \"GET\", fields: [\"x-token\"], .. }"
    );
    assert_eq!(format!("{:?}", received.target), "Url(..)");
    let parted = parted(None, Some("me:tok-4f9a@notes.example"), None);
    assert_eq!(format!("{:?}", parted.target), "Parts { .. }");
}

/// An answer of `status` and `body`, with a type, two cookies and its length.
fn response(status: u16, body: &[u8]) -> Response {
    http::Response::builder()
        .status(status)
        .header("content-type", "text/plain")
        .header("set-cookie", "a=1")
        .header("set-cookie", "b=2")
        .header("content-length", "4")
        .body(body.to_vec())
        .unwrap()
}

/// The names of the headers of `sent`, in order.
fn names(sent: &Sent) -> Vec<&str> {
    sent.fields.iter().map(|(name, _)| name.as_str()).collect()
}

const MEASURED: [&str; 4] = ["content-type", "set-cookie", "set-cookie", "content-length"];

#[test]
fn an_answer_is_its_status_its_headers_in_order_and_its_body() {
    let sent = Sent::answering(&Method::GET, response(201, b"made"));
    assert_eq!(sent.status, 201);
    assert_eq!(names(&sent), MEASURED);
    assert_eq!(sent.fields[1].1, b"a=1");
    assert_eq!(sent.fields[2].1, b"b=2");
    assert_eq!(sent.body.as_deref(), Some(&b"made"[..]));
}

#[test]
fn an_answer_that_sends_no_body_announces_no_length() {
    let head = Sent::answering(&Method::HEAD, response(200, b""));
    assert_eq!(names(&head), MEASURED[..3]);
    assert_eq!(head.body.as_deref(), Some(&b""[..]));
    for status in [204, 205, 304] {
        let sent = Sent::answering(&Method::GET, response(status, b""));
        assert_eq!(names(&sent), MEASURED[..3], "{status}");
        assert_eq!(sent.body, None, "{status}");
    }
}

#[test]
fn a_runtime_that_holds_no_body_to_a_length_is_handed_it() {
    for status in [200, 304] {
        let sent = Sent::keeping_length(response(status, b""));
        assert_eq!(names(&sent), MEASURED, "{status}");
    }
}

#[test]
fn a_status_that_has_no_body_is_sent_without_one_and_the_rest_with_theirs() {
    for status in [100, 101, 199, 204, 205, 304] {
        let sent = Sent::keeping_length(response(status, b"x"));
        assert_eq!(sent.body, None, "{status}");
    }
    for status in [200, 203, 206, 303, 305, 404, 599, 600] {
        let sent = Sent::keeping_length(response(status, b"x"));
        assert_eq!(sent.body.as_deref(), Some(&b"x"[..]), "{status}");
    }
}

#[test]
fn a_status_fetch_cannot_send_is_answered_500_alone() {
    let fetchable = |status| Sent::keeping_length(response(status, b"x")).fetchable();
    for status in [100, 101, 199, 600, 999] {
        let sent = fetchable(status);
        assert_eq!(sent.status, 500, "{status}");
        assert_eq!(names(&sent), Vec::<&str>::new(), "{status}");
        assert_eq!(sent.body, None, "{status}");
    }
    for status in [200, 599] {
        let sent = fetchable(status);
        assert_eq!(sent.status, status);
        assert_eq!(names(&sent), MEASURED);
        assert_eq!(sent.body.as_deref(), Some(&b"x"[..]));
    }
}

#[test]
fn each_byte_of_a_value_is_the_character_of_its_own_number() {
    let mut written = Response::default();
    let value = HeaderValue::from_bytes(b"caf\xe9").unwrap();
    written.headers_mut().insert("x-name", value);
    let sent = Sent::keeping_length(written);
    let texts: Vec<_> = sent.texts().collect();
    assert_eq!(texts, [("x-name", "caf\u{e9}".to_owned())]);
}

#[test]
fn an_answer_shows_the_names_of_its_headers_and_measures_its_body() {
    let shown = format!("{:?}", Sent::keeping_length(response(200, b"tok-4f9a")));
    assert_eq!(
        shown,
        "Sent { status: 200, fields: [\"content-type\", \"set-cookie\", \"set-cookie\", \"content-length\"], body: Some(8) }"
    );
}

#[test]
fn what_the_application_could_not_answer_is_a_status_alone() {
    for (unserved, status) in [
        (Unserved::Unbuilt, 503),
        (Unserved::Unread, 400),
        (Unserved::Waited, 500),
    ] {
        let sent = Sent::from(unserved);
        assert_eq!(sent.status, status, "{unserved}");
        assert_eq!(names(&sent), Vec::<&str>::new());
        assert_eq!(sent.body.as_deref(), Some(&b""[..]));
    }
}

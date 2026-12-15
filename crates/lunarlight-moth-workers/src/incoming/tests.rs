use http::Version;

use lunarlight_testkit::pairs as headers;

use super::*;

#[test]
fn a_request_is_its_method_its_url_and_its_headers_in_order() {
    let parts = head(
        "PATCH",
        "https://notes.example/notes/7?draft=1",
        headers(&[("accept", "text/plain"), ("x-tag", "one"), ("x-tag", "two")]),
    )
    .unwrap();
    assert_eq!(parts.method, Method::PATCH);
    assert_eq!(parts.uri.path(), "/notes/7");
    assert_eq!(parts.uri.query(), Some("draft=1"));
    assert_eq!(parts.uri.host(), Some("notes.example"));
    assert_eq!(parts.version, Version::HTTP_11);
    assert_eq!(parts.headers.get("accept").unwrap(), "text/plain");
    let tags: Vec<_> = parts.headers.get_all("x-tag").iter().collect();
    assert_eq!(tags, ["one", "two"]);
}

#[test]
fn the_client_cloudflare_names_is_put_beside_the_request() {
    let parts = head(
        "GET",
        "https://notes.example/",
        headers(&[("cf-connecting-ip", "2001:db8::7")]),
    )
    .unwrap();
    assert_eq!(
        Peer::subject_of(&parts).as_deref(),
        Some("2001:db8:0:0::/64")
    );
    let parts = head("GET", "https://notes.example/", headers(&[])).unwrap();
    assert_eq!(Peer::of(&parts), None);
}

#[test]
fn a_method_of_its_own_is_kept_as_it_is_written() {
    let parts = head("PURGE", "https://notes.example/", headers(&[])).unwrap();
    assert_eq!(parts.method.as_str(), "PURGE");
}

#[test]
fn each_character_of_a_value_is_the_byte_of_its_own_number() {
    // `é` as Fetch hands over the byte 0xE9.
    let parts = head(
        "GET",
        "https://notes.example/",
        headers(&[("x-name", "caf\u{e9}")]),
    )
    .unwrap();
    assert_eq!(parts.headers.get("x-name").unwrap().as_bytes(), b"caf\xe9");
}

#[test]
fn what_cannot_be_held_is_refused_and_says_what() {
    let url = "https://notes.example/";
    for (method, url, pairs, refused) in [
        ("GE T", url, vec![], Unread::Method),
        ("GET", "https://notes example/", vec![], Unread::Target),
        ("GET", url, vec![("x name", "one")], Unread::Header),
        ("GET", url, vec![("x-name", "\u{100}")], Unread::Header),
        ("GET", url, vec![("x-name", "one\ntwo")], Unread::Header),
    ] {
        assert_eq!(
            head(method, url, headers(&pairs)).err(),
            Some(refused),
            "{method} {url}"
        );
    }
    assert_eq!(
        Unread::Method.to_string(),
        "the request's method is no token"
    );
    assert_eq!(Unread::Target.to_string(), "the request's URL is no URI");
    assert_eq!(
        Unread::Header.to_string(),
        "a header of the request cannot be held as one"
    );
}

#[test]
fn a_request_asks_for_a_websocket_by_its_upgrade_header_in_any_case() {
    let asks = |pairs: &[(&str, &str)]| {
        upgrades(&head("GET", "https://notes.example/room", headers(pairs)).unwrap())
    };
    assert!(asks(&[("upgrade", "websocket")]));
    assert!(asks(&[("upgrade", "WebSocket")]));
    assert!(asks(&[("upgrade", "h2c, websocket")]));
    assert!(asks(&[("upgrade", "h2c"), ("upgrade", "websocket")]));
    assert!(!asks(&[("upgrade", "h2c")]));
    assert!(!asks(&[("upgrade", "websockets")]));
    assert!(!asks(&[("connection", "upgrade")]));
    assert!(!asks(&[]));
}

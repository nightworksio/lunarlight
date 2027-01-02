use http::HeaderName;
use lunarlight_moth::Peer;

use super::*;

/// The texts of `headers`.
fn texts(headers: &[(&str, &str)]) -> Vec<(String, String)> {
    let headers = headers.iter();
    headers
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

/// The head of a `GET` with `headers`, sent from `client`, its client
/// named by `trusted`.
fn asked(headers: &[(&str, &str)], trusted: &TrustedHeaders, client: Option<IpAddr>) -> Parts {
    let url = "https://notes.example/room?draft=1".to_owned();
    head("GET".to_owned(), url, texts(headers), trusted, client).unwrap()
}

#[test]
fn a_request_is_what_the_runtime_s_texts_say() {
    let none = TrustedHeaders::none();
    let parts = asked(&[("x-tag", "caf\u{e9}"), ("x-tag", "two")], &none, None);
    assert_eq!(parts.method, "GET");
    assert_eq!(parts.uri, "https://notes.example/room?draft=1");
    let tags: Vec<_> = parts.headers.get_all("x-tag").iter().collect();
    // `\u{e9}` is how Fetch hands over the byte 0xE9.
    assert_eq!(tags, [&b"caf\xe9"[..], &b"two"[..]]);
    let url = "https://notes.example/".to_owned();
    let refused = head("GE T".to_owned(), url, [], &none, None);
    assert_eq!(refused.err(), Some(HandoverError::Method));
}

#[test]
fn the_client_the_runtime_names_is_put_beside_the_request() {
    let none = TrustedHeaders::none();
    let client = "192.0.2.7".parse().ok();
    let parts = asked(&[("x-forwarded-for", "198.51.100.1")], &none, client);
    assert_eq!(Peer::of(&parts).map(Peer::address), client);
    let parts = asked(&[("x-forwarded-for", "198.51.100.1")], &none, None);
    assert_eq!(Peer::of(&parts), None);
}

#[test]
fn a_header_the_runtime_writes_names_the_client_where_it_is_trusted() {
    let named = HeaderName::from_static("cf-connecting-ip");
    let trusted = TrustedHeaders::none().client(named);
    let client = "192.0.2.7".parse().ok();
    let parts = asked(&[("cf-connecting-ip", "2001:db8::7")], &trusted, client);
    assert_eq!(
        Peer::subject_of(&parts).as_deref(),
        Some("2001:db8:0:0::/64")
    );
    let parts = asked(
        &[("cf-connecting-ip", "2001:db8::7")],
        &TrustedHeaders::none(),
        None,
    );
    assert_eq!(Peer::of(&parts), None);
}

#[test]
fn a_client_is_read_with_or_without_the_brackets_of_a_url() {
    let six: Option<IpAddr> = "2001:db8::7".parse().ok();
    assert_eq!(address("2001:db8::7"), six);
    assert_eq!(address("[2001:db8::7]"), six);
    assert_eq!(address("192.0.2.7"), "192.0.2.7".parse().ok());
    assert_eq!(address("[192.0.2.7"), None);
    assert_eq!(address("localhost"), None);
    assert_eq!(address(""), None);
}

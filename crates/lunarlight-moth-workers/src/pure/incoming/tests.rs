use lunarlight_moth::Peer;
use lunarlight_moth::handover::HandoverError;
use lunarlight_testkit::pairs;

use super::*;

/// The head of the request whose method, URL and headers a Worker hands
/// over, read as any runtime of Fetch reads one, believing what a Worker
/// believes.
fn head(
    method: String,
    url: String,
    headers: impl IntoIterator<Item = (String, String)>,
) -> Result<Parts, HandoverError> {
    lunarlight_moth_fetch_handler::head(method, url, headers, &trusted(), None)
}

/// The head of a `GET` with `headers`.
fn asked(headers: &[(&str, &str)]) -> Parts {
    let url = "https://notes.example/room?draft=1".to_owned();
    head("GET".to_owned(), url, pairs(headers)).unwrap()
}

#[test]
fn a_request_is_what_the_runtime_s_texts_say() {
    let parts = asked(&[("x-tag", "caf\u{e9}"), ("x-tag", "two")]);
    assert_eq!(parts.method, "GET");
    assert_eq!(parts.uri, "https://notes.example/room?draft=1");
    let tags: Vec<_> = parts.headers.get_all("x-tag").iter().collect();
    // `\u{e9}` is how Fetch hands over the byte 0xE9.
    assert_eq!(tags, [&b"caf\xe9"[..], &b"two"[..]]);
    let refused = head("GE T".to_owned(), "https://notes.example/".to_owned(), []);
    assert_eq!(refused.err(), Some(HandoverError::Method));
}

#[test]
fn the_client_cloudflare_names_is_put_beside_the_request_and_no_other() {
    let parts = asked(&[
        ("cf-connecting-ip", "2001:db8::7"),
        ("x-forwarded-for", "192.0.2.7"),
    ]);
    assert_eq!(
        Peer::subject_of(&parts).as_deref(),
        Some("2001:db8:0:0::/64")
    );
    let parts = asked(&[("x-forwarded-for", "192.0.2.7")]);
    assert_eq!(Peer::of(&parts), None);
}

#[test]
fn a_request_asks_for_a_websocket_by_its_upgrade_header_in_any_case() {
    let asks = |pairs: &[(&str, &str)]| upgrades(&asked(pairs));
    assert!(asks(&[("upgrade", "websocket")]));
    assert!(asks(&[("upgrade", "WebSocket")]));
    assert!(asks(&[("upgrade", "h2c, websocket")]));
    assert!(asks(&[("upgrade", "h2c"), ("upgrade", "websocket")]));
    assert!(!asks(&[("upgrade", "h2c")]));
    assert!(!asks(&[("upgrade", "websockets")]));
    assert!(!asks(&[("connection", "upgrade")]));
    assert!(!asks(&[]));
}

use lunarlight_said::Says as _;
use lunarlight_secret::Secret;

use super::*;
use crate::Handshake;

fn at(url: &str) -> Result<Place, PlaceError> {
    Handshake::new(url).place()
}

/// What a place holds, the path and query shown.
fn held(place: &Place) -> (bool, &str, u16, &str, &str) {
    (
        place.secured(),
        place.host(),
        place.port(),
        place.authority(),
        place.target(),
    )
}

#[test]
fn a_websocket_url_is_read_into_its_place() {
    for (url, expected) in [
        (
            "wss://gateway.example/?v=10&encoding=json#here",
            (
                true,
                "gateway.example",
                443,
                "gateway.example",
                "/?v=10&encoding=json",
            ),
        ),
        (
            "WS://[::1]:8080?t=1",
            (false, "::1", 8080, "[::1]:8080", "/?t=1"),
        ),
        ("ws://192.0.2.7", (false, "192.0.2.7", 80, "192.0.2.7", "/")),
        ("wss://[::1]/a", (true, "::1", 443, "[::1]", "/a")),
        (
            "Wss://gateway.example:8443#only",
            (true, "gateway.example", 8443, "gateway.example:8443", "/"),
        ),
        (
            "ws://gateway.example:0080",
            (false, "gateway.example", 80, "gateway.example:0080", "/"),
        ),
    ] {
        let place = at(url).unwrap();
        assert_eq!(held(&place), expected, "{url}");
    }
}

#[test]
fn a_url_that_is_no_websocket_s_is_refused_with_why() {
    for (url, why) in [
        ("https://gateway.example/", PlaceError::Scheme),
        ("wss:/gateway.example", PlaceError::Scheme),
        ("wss:gateway.example", PlaceError::Scheme),
        ("wsss://gateway.example/", PlaceError::Scheme),
        ("wss", PlaceError::Scheme),
        ("", PlaceError::Scheme),
        ("wss://bot:t-1@gateway.example/", PlaceError::User),
        ("ws://bot@gateway.example", PlaceError::User),
        ("wss://gateway.example\\@elsewhere/", PlaceError::User),
        ("wss://[::1/", PlaceError::Host),
        ("wss:///gateway.example", PlaceError::Host),
        ("wss://:443/", PlaceError::Host),
        ("wss://[::1]x/", PlaceError::Port),
        ("ws://[]/", PlaceError::Host),
        // The host ends at its first `:`, as every component reads it.
        ("ws://a:b:80/", PlaceError::Port),
        ("wss://[::1]:/", PlaceError::Port),
        ("wss://gateway.example:/", PlaceError::Port),
        ("wss://gateway.example:44a/", PlaceError::Port),
        ("wss://gateway.example:+443/", PlaceError::Port),
        ("wss://gateway.example:70000/", PlaceError::Port),
        ("wss://gateway.example/a b", PlaceError::Target),
        ("wss://gateway.example/\u{fc}", PlaceError::Target),
        ("wss://gateway.example/?a=\t", PlaceError::Target),
    ] {
        assert_eq!(at(url).err(), Some(why), "{url}");
    }
}

#[test]
fn each_refusal_reads_as_a_sentence_and_names_its_kind() {
    for (error, kind, said) in [
        (PlaceError::Scheme, "scheme", "it is no ws: or wss: URL"),
        (
            PlaceError::User,
            "user",
            "it names a user, and a credential goes in a header",
        ),
        (PlaceError::Host, "host", "its host cannot be read"),
        (PlaceError::Port, "port", "its port cannot be read"),
        (
            PlaceError::Target,
            "target",
            "its path or query cannot be sent as it is written",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
        assert_eq!(error.said().id(), format!("socket.url.{kind}"));
    }
}

#[test]
fn a_place_shows_where_it_leads_and_nothing_it_asks_for() {
    let ticket =
        SecretText::plain("wss://push.example/live?ticket=").and_secret(Secret::new("t-1"));
    let place = Handshake::new(ticket).place().unwrap();
    assert_eq!(place.target(), "/live?ticket=t-1");
    assert_eq!(
        format!("{place:?}"),
        "Place { secured: true, host: \"push.example\", port: 443, .. }"
    );
    assert_eq!(place.clone(), place);
}

#[test]
fn a_socket_s_url_is_the_web_url_it_shares_a_host_with_its_secrets_where_they_were() {
    let ticket = SecretText::plain("WSS://push.example/?ticket=")
        .and_secret(Secret::new("t-1"))
        .and("&v=2");
    let web = Handshake::new(ticket).web().unwrap();
    assert_eq!(
        web.expose().as_str(),
        "https://push.example/?ticket=t-1&v=2"
    );
    assert_eq!(
        web.redacted(),
        "https://push.example/?ticket=[REDACTED]&v=2"
    );
    for (url, asked) in [
        ("wss://gateway.example", "https://gateway.example"),
        ("ws://localhost:8080/live", "http://localhost:8080/live"),
        ("Ws://[::1]:80/#part", "http://[::1]:80/#part"),
        (
            "wss://gateway.example/at@sign?user=a@b",
            "https://gateway.example/at@sign?user=a@b",
        ),
    ] {
        let web = Handshake::new(url).web().unwrap();
        assert_eq!(web.expose().as_str(), asked, "{url}");
    }
    let whole = SecretText::secret(Secret::new("ws://gateway.example/?t=1"));
    let web = Handshake::new(whole).web().unwrap();
    assert_eq!(web.expose().as_str(), "http://gateway.example/?t=1");
    assert!(matches!(web.segments(), [Segment::Secret(_)]));
}

#[test]
fn no_web_url_is_given_for_a_url_no_socket_is_opened_to() {
    for (url, why) in [
        ("https://gateway.example/", PlaceError::Scheme),
        ("wss://bot@gateway.example/", PlaceError::User),
        ("wss://gateway.example/a b", PlaceError::Target),
    ] {
        assert_eq!(Handshake::new(url).web().err(), Some(why), "{url}");
    }
    let split = SecretText::plain("w").and("ss://gateway.example/");
    assert_eq!(Handshake::new(split).web().err(), Some(PlaceError::Scheme));
    assert_eq!(
        Handshake::new(SecretText::default()).web().err(),
        Some(PlaceError::Scheme)
    );
}

#[test]
fn a_handshake_is_sent_to_the_socket_url_a_web_url_spells() {
    let handshake = Handshake::new("WSS://API.example:443")
        .header("authorization", SecretText::secret(Secret::new("tok")))
        .at_most(1 << 10);
    let judged = SecretText::plain("https://api.example/?ticket=").and_secret(Secret::new("t-1"));
    let sent = handshake.clone().at_web(&judged).unwrap();
    assert_eq!(sent.url.expose().as_str(), "wss://api.example/?ticket=t-1");
    assert_eq!(sent.url.redacted(), "wss://api.example/?ticket=[REDACTED]");
    assert_eq!(
        (sent.headers, sent.most),
        (handshake.headers.clone(), 1 << 10)
    );
    let plain = handshake
        .clone()
        .at_web(&SecretText::plain("HTTP://a.example/"));
    assert_eq!(plain.unwrap().url.expose().as_str(), "ws://a.example/");
    for (web, why) in [
        ("ftp://api.example/", PlaceError::Scheme),
        ("api.example", PlaceError::Scheme),
        ("https://bot@api.example/", PlaceError::User),
    ] {
        let refused = handshake.clone().at_web(&SecretText::plain(web));
        assert_eq!(refused.err(), Some(why), "{web}");
    }
}

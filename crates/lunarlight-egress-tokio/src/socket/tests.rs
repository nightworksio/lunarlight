use super::*;

fn at(url: &str) -> Result<Place<'_>, &'static str> {
    place(url)
}

fn target(text: &str) -> Zeroizing<String> {
    Zeroizing::new(text.to_owned())
}

#[test]
fn a_websocket_url_is_read_into_its_place() {
    assert_eq!(
        at("wss://gateway.example/?v=10&encoding=json#here"),
        Ok(Place {
            secured: true,
            host: "gateway.example",
            port: 443,
            authority: "gateway.example",
            target: target("/?v=10&encoding=json"),
        })
    );
    assert_eq!(
        at("WS://[::1]:8080?t=1"),
        Ok(Place {
            secured: false,
            host: "::1",
            port: 8080,
            authority: "[::1]:8080",
            target: target("/?t=1"),
        })
    );
    assert_eq!(
        at("ws://192.0.2.7"),
        Ok(Place {
            secured: false,
            host: "192.0.2.7",
            port: 80,
            authority: "192.0.2.7",
            target: target("/"),
        })
    );
    assert_eq!(at("wss://[::1]/a").map(|place| place.port), Ok(443));
}

#[test]
fn a_url_that_is_no_websocket_s_is_refused_with_why() {
    for (url, why) in [
        ("https://gateway.example/", "it is no ws: or wss: URL"),
        ("wss:/gateway.example", "it is no ws: or wss: URL"),
        (
            "wss://bot:t-1@gateway.example/",
            "it names a user, and a credential goes in a header",
        ),
        ("wss://[::1/", "its host cannot be read"),
        ("wss://[::1]x/", "its port cannot be read"),
        ("wss://gateway.example:/", "its port cannot be read"),
        ("wss://gateway.example:44a/", "its port cannot be read"),
        ("wss://gateway.example:70000/", "its port cannot be read"),
        (
            "wss://gateway.example/a b",
            "its path or query cannot be sent as it is written",
        ),
        (
            "wss://gateway.example/ü",
            "its path or query cannot be sent as it is written",
        ),
    ] {
        assert_eq!(at(url).err(), Some(why), "{url}");
    }
}

#[test]
fn the_key_is_answered_as_the_rfc_s_example_answers_it() {
    // RFC 6455 §1.3.
    assert_eq!(
        accepted("dGhlIHNhbXBsZSBub25jZQ=="),
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );
}

fn handshake() -> Handshake {
    Handshake::new("wss://gateway.example/?v=10")
}

fn asked(handshake: &Handshake) -> Result<String, String> {
    let url = handshake.url.expose();
    let at = place(&url).unwrap();
    request(handshake, &at, "a2V5").map(|asked| asked.as_str().to_owned())
}

#[test]
fn the_request_carries_the_protocol_s_headers_then_the_caller_s() {
    let token = SecretText::plain("Bot ").then_secret(lunarlight_secret::Secret::new("t-1"));
    let handshake = handshake()
        .protocol("v1.chat")
        .protocol("v2.chat")
        .header("authorization", token)
        .header("origin", "https://app.example");
    assert_eq!(
        asked(&handshake).unwrap(),
        "GET /?v=10 HTTP/1.1\r\nHost: gateway.example\r\nUpgrade: websocket\r\n\
         Connection: Upgrade\r\nSec-WebSocket-Key: a2V5\r\nSec-WebSocket-Version: 13\r\n\
         Sec-WebSocket-Protocol: v1.chat, v2.chat\r\nauthorization: Bot t-1\r\n\
         origin: https://app.example\r\n\r\n"
    );
}

#[test]
fn a_header_that_cannot_be_sent_or_stands_in_for_the_protocol_s_is_refused() {
    for (refused, why) in [
        (
            handshake().header("x-a", "1\r\nhost: elsewhere"),
            "the header x-a cannot be sent",
        ),
        (
            handshake().header("x a", "1"),
            "a header's name cannot be sent",
        ),
        (
            handshake().header("", "1"),
            "a header's name cannot be sent",
        ),
        (
            handshake().header("Sec-WebSocket-Key", "a2V5"),
            "the header Sec-WebSocket-Key is the handshake's own",
        ),
        (
            handshake().header("HOST", "elsewhere"),
            "the header HOST is the handshake's own",
        ),
        (
            handshake().protocol("v1, v2"),
            "its sub-protocols cannot be sent",
        ),
        (
            handshake().protocol("v1,v2"),
            "its sub-protocols cannot be sent",
        ),
    ] {
        assert_eq!(asked(&refused).err().as_deref(), Some(why));
    }
    assert!(asked(&handshake().header("x-a", "tab\tseparated")).is_ok());
}

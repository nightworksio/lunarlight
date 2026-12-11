use super::*;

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
    let at = handshake.place().unwrap();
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
fn a_request_is_refused_where_the_handshake_says_it_cannot_be_sent() {
    let token = || SecretText::plain("Bot ").then_secret(lunarlight_secret::Secret::new("t-1"));
    for refused in [
        handshake().header("x-a", "1\r\nhost: elsewhere"),
        handshake().header("HOST", "elsewhere"),
        handshake().protocol("v1, v2"),
        handshake().header("x/a", "1"),
        Handshake::new("ws://gateway.example/").header("authorization", token()),
    ] {
        assert_eq!(asked(&refused).err(), refused.unsendable());
        assert!(refused.unsendable().is_some());
    }
    assert!(asked(&handshake().header("x-a", "tab\tseparated")).is_ok());
    let allowed = Handshake::new("ws://localhost:8080/live")
        .header("authorization", token())
        .cleartext_allowed();
    assert_eq!(
        asked(&allowed).unwrap(),
        "GET /live HTTP/1.1\r\nHost: localhost:8080\r\nUpgrade: websocket\r\n\
         Connection: Upgrade\r\nSec-WebSocket-Key: a2V5\r\nSec-WebSocket-Version: 13\r\n\
         authorization: Bot t-1\r\n\r\n"
    );
}

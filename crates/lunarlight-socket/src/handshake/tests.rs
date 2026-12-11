use lunarlight_secret::Secret;

use super::*;

#[test]
fn a_handshake_is_written_as_a_request_is() {
    let token = Secret::new("tok-4f9a");
    let handshake = Handshake::new("wss://gateway.example/?v=10")
        .header("authorization", SecretText::secret(token))
        .protocol("json")
        .protocol("etf")
        .at_most(4 << 20);
    assert_eq!(
        handshake.url.expose().as_str(),
        "wss://gateway.example/?v=10"
    );
    assert_eq!(
        handshake
            .headers
            .get("authorization")
            .map(|value| value.expose().to_string()),
        Some("tok-4f9a".to_owned())
    );
    assert_eq!(handshake.protocols, ["json", "etf"]);
    assert_eq!(handshake.most, 4_194_304);
    assert!(!handshake.cleartext);
    assert_eq!(handshake.addresses, None);
    assert!(!format!("{handshake:?}").contains("tok-4f9a"));
}

#[test]
fn a_handshake_reads_16_mib_by_default_and_allows_no_cleartext() {
    let handshake = Handshake::new("ws://localhost:8080/");
    assert_eq!(handshake.most, 16_777_216);
    assert_eq!(Handshake::MESSAGE, 16_777_216);
    assert!(handshake.cleartext_allowed().cleartext);
}

#[test]
fn only_a_wss_url_is_secured() {
    for (url, secured) in [
        ("wss://gateway.example/", true),
        ("WSS://gateway.example/", true),
        ("ws://gateway.example/", false),
        ("https://gateway.example/", false),
        ("wss", false),
        ("", false),
    ] {
        assert_eq!(Handshake::new(url).secured(), secured, "{url}");
    }
}

#[test]
fn a_secret_in_the_url_or_a_header_is_one_the_handshake_holds() {
    let plain = Handshake::new("wss://gateway.example/").header("user-agent", "bot");
    assert!(!plain.holds_secret());
    let ticket = SecretText::plain("wss://push.example/?ticket=").then_secret(Secret::new("t-1"));
    assert!(Handshake::new(ticket).holds_secret());
    let signed = plain.header("authorization", SecretText::secret(Secret::new("tok")));
    assert!(signed.holds_secret());
}

fn gateway() -> Handshake {
    Handshake::new("wss://gateway.example/?v=10")
}

#[test]
fn a_header_that_cannot_be_sent_or_stands_in_for_the_protocol_s_is_refused() {
    for (refused, why) in [
        (
            gateway().header("x-a", "1\r\nhost: elsewhere"),
            "the header x-a cannot be sent",
        ),
        (
            gateway().header("x-a", "1\0"),
            "the header x-a cannot be sent",
        ),
        (
            gateway().header("x a", "1"),
            "a header's name cannot be sent",
        ),
        (
            gateway().header("x:a", "1"),
            "a header's name cannot be sent",
        ),
        (
            gateway().header("x,a", "1"),
            "a header's name cannot be sent",
        ),
        (
            gateway().header("x\u{e9}", "1"),
            "a header's name cannot be sent",
        ),
        (gateway().header("", "1"), "a header's name cannot be sent"),
        (
            gateway().header("x/a", "1"),
            "a header's name cannot be sent",
        ),
        (
            gateway().header("x(a)", "1"),
            "a header's name cannot be sent",
        ),
        (
            gateway().header("x@a", "1"),
            "a header's name cannot be sent",
        ),
        (
            gateway().header("x\"a", "1"),
            "a header's name cannot be sent",
        ),
        (
            gateway().protocol("v1/chat"),
            "its sub-protocols cannot be sent",
        ),
        (
            gateway().protocol("[v1]"),
            "its sub-protocols cannot be sent",
        ),
        (
            gateway().header("Sec-WebSocket-Key", "a2V5"),
            "the header Sec-WebSocket-Key is the handshake's own",
        ),
        (
            gateway().header("HOST", "elsewhere"),
            "the header HOST is the handshake's own",
        ),
        (
            gateway().header("sec-websocket-protocol", "v1"),
            "the header sec-websocket-protocol is the handshake's own",
        ),
        (
            gateway().protocol("v1, v2"),
            "its sub-protocols cannot be sent",
        ),
        (
            gateway().protocol("v1,v2"),
            "its sub-protocols cannot be sent",
        ),
        (gateway().protocol(""), "its sub-protocols cannot be sent"),
        (
            gateway().protocol("v1").header("x a", "1"),
            "a header's name cannot be sent",
        ),
        (
            gateway().protocol("v 1").header("x a", "1"),
            "its sub-protocols cannot be sent",
        ),
    ] {
        assert_eq!(refused.unsendable().as_deref(), Some(why));
    }
    for sendable in [
        gateway(),
        gateway().header("x-a", "tab\tseparated"),
        gateway().header("x-a", "caf\u{e9}"),
        gateway().header("x-a", ""),
        gateway()
            .protocol("v1.chat")
            .header("origin", "https://app.example"),
        gateway()
            .protocol("graphql-transport-ws")
            .header("x-a!#$%&'*+-.^_`|~1", "1"),
        gateway().header("x-a", SecretText::secret(Secret::new("tok"))),
    ] {
        assert_eq!(sendable.unsendable(), None);
    }
}

#[test]
fn a_server_chooses_one_sub_protocol_of_those_offered_or_none_where_none_was() {
    let offered = gateway().protocol("v1.chat").protocol("v2.chat");
    assert_eq!(offered.unchosen(&["v2.chat"]), None);
    assert_eq!(offered.unchosen(&["v1.chat"]), None);
    assert_eq!(
        offered.unchosen(&[]),
        Some("it chose none of the sub-protocols offered")
    );
    for unoffered in [
        &["v3.chat"][..],
        &["V1.CHAT"],
        &["v1.chat, v2.chat"],
        &["v1.chat", "v2.chat"],
    ] {
        assert_eq!(
            offered.unchosen(unoffered),
            Some("it chose a sub-protocol that was not offered"),
            "{unoffered:?}"
        );
    }
    assert_eq!(gateway().unchosen(&[]), None);
    assert_eq!(
        gateway().unchosen(&["v1.chat"]),
        Some("it chose a sub-protocol that was not offered")
    );
}

#[test]
fn a_secret_is_unsendable_over_a_socket_that_is_not_secured_unless_allowed() {
    let why = "it is not secured, so no secret is sent in its handshake";
    let token = || SecretText::plain("Bot ").then_secret(Secret::new("t-1"));
    let signed = Handshake::new("ws://gateway.example/").header("authorization", token());
    assert!(signed.exposes_secret());
    assert_eq!(signed.unsendable().as_deref(), Some(why));
    let ticket = SecretText::plain("ws://push.example/?ticket=").then_secret(Secret::new("t-1"));
    assert_eq!(Handshake::new(ticket).unsendable().as_deref(), Some(why));
    for sendable in [
        signed.clone().cleartext_allowed(),
        Handshake::new("wss://gateway.example/").header("authorization", token()),
        Handshake::new("WSS://gateway.example/").header("authorization", token()),
        Handshake::new("ws://gateway.example/").header("user-agent", "bot"),
    ] {
        assert!(!sendable.exposes_secret());
        assert_eq!(sendable.unsendable(), None);
    }
    let both = Handshake::new("ws://gateway.example/")
        .header("x a", "1")
        .header("authorization", token());
    assert_eq!(
        both.unsendable().as_deref(),
        Some("a header's name cannot be sent"),
        "what cannot be written at all is said first"
    );
}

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
fn a_debugged_handshake_shows_no_ticket_given_as_plain_text() {
    let handshake = Handshake::new("wss://gateway.example/live?ticket=given")
        .header("authorization", SecretText::secret(Secret::new("tok-4f9a")))
        .protocol("json")
        .at_most(9);
    assert_eq!(
        format!("{handshake:?}"),
        "Handshake { url: \"wss://gateway.example/live?[REDACTED]\", \
         headers: {\"authorization\": \"[REDACTED]\"}, protocols: [\"json\"], most: 9, \
         cleartext: false, addresses: None }"
    );
}

#[test]
fn a_debugged_handshake_shows_no_key_given_as_a_sub_protocol() {
    let handshake = Handshake::new("wss://gateway.example/live")
        .protocol("realtime")
        .protocol("openai-insecure-api-key.given");
    assert!(
        format!("{handshake:?}")
            .contains("protocols: [\"realtime\", \"openai-insecure-api-key.[REDACTED]\"]")
    );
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
    let ticket = SecretText::plain("wss://push.example/?ticket=").and_secret(Secret::new("t-1"));
    assert!(Handshake::new(ticket).holds_secret());
    let signed = plain.header("authorization", SecretText::secret(Secret::new("tok")));
    assert!(signed.holds_secret());
}

fn gateway() -> Handshake {
    Handshake::new("wss://gateway.example/?v=10")
}

#[test]
fn a_header_that_cannot_be_written_as_one_is_refused_by_the_reason_its_headers_give() {
    let value = "a header cannot be sent: a header's value is ASCII, with no control byte but a \
                 tab and no white space at either end, at byte 1";
    for refused in [
        gateway().header("x-a", "1\r\nhost: elsewhere"),
        gateway().header("x-a", "1\0"),
        gateway().header("x-a", "1\u{1}"),
        gateway().header("x-a", "1\u{7f}"),
        gateway().header("x-a", "1 "),
        gateway().header("x-a", "1\u{e9}"),
    ] {
        assert_eq!(refused.unsendable().as_deref(), Some(value));
    }
    let name = |at| {
        format!("a header cannot be sent: a header's name is a token of RFC 9110, at byte {at}")
    };
    for named in ["x a", "x:a", "x,a", "x\u{e9}", "x/a", "x(a)", "x@a", "x\"a"] {
        let refused = gateway().header(named, "1");
        assert_eq!(refused.unsendable(), Some(name(1)), "{named}");
    }
    assert_eq!(gateway().header("", "1").unsendable(), Some(name(0)));
}

#[test]
fn a_header_that_cannot_be_sent_or_stands_in_for_the_protocol_s_is_refused() {
    for (refused, why) in [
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
            "a header cannot be sent: a header's name is a token of RFC 9110, at byte 1",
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
    let token = || SecretText::plain("Bot ").and_secret(Secret::new("t-1"));
    let signed = Handshake::new("ws://gateway.example/").header("authorization", token());
    assert!(signed.exposes_secret());
    assert_eq!(signed.unsendable().as_deref(), Some(why));
    let ticket = SecretText::plain("ws://push.example/?ticket=").and_secret(Secret::new("t-1"));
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
        Some("a header cannot be sent: a header's name is a token of RFC 9110, at byte 1"),
        "what cannot be written at all is said first"
    );
}

/// A token named `GATEWAY_TOKEN`, bound to `gateway.example` alone.
fn bound_token() -> Secret<String> {
    let token: Secret<String> = Secret::named("GATEWAY_TOKEN", "tok-4f9a");
    token.only_to(["gateway.example"]).unwrap()
}

#[test]
fn a_bound_secret_is_sent_in_a_handshake_to_its_host_alone() {
    let to =
        |url: &str| Handshake::new(url).header("authorization", SecretText::secret(bound_token()));
    let here = to("wss://Gateway.Example.:8443/?v=10");
    assert_eq!(here.misdirected(), None);
    assert_eq!(here.unsendable(), None);

    let there = to("wss://gateway.evil.example/?v=10");
    let refused = there.misdirected().unwrap();
    assert_eq!(refused.kind(), "unlisted");
    assert_eq!(refused.secret(), Some("GATEWAY_TOKEN"));
    assert_eq!(refused.host(), Some("gateway.evil.example"));
    assert_eq!(there.unsendable(), Some(refused.to_string()));
    assert!(!format!("{refused} {refused:?}").contains("tok-4f9a"));
}

/// A `ws:` socket is plain, whatever the handshake allows: where a bound
/// secret may go is its binding's to say.
#[test]
fn a_bound_secret_is_sent_over_a_plain_socket_only_where_its_binding_takes_one() {
    let plain = Handshake::new("ws://gateway.example/")
        .header("authorization", SecretText::secret(bound_token()))
        .cleartext_allowed();
    assert_eq!(plain.misdirected().unwrap().kind(), "plain");
    assert!(plain.unsendable().is_some());

    let token: Secret<String> = Secret::named("GATEWAY_TOKEN", "tok-4f9a");
    let over_plain = lunarlight_secret::Bound::new(["gateway.example"])
        .unwrap()
        .over_plain();
    let allowed = Handshake::new("ws://gateway.example/")
        .header(
            "authorization",
            SecretText::secret(token.bound_to(over_plain)),
        )
        .cleartext_allowed();
    assert_eq!(allowed.misdirected(), None);
    assert_eq!(allowed.unsendable(), None);
}

#[test]
fn a_bound_secret_in_a_handshake_s_url_is_held_to_its_hosts() {
    let ticket = |url: &str| Handshake::new(SecretText::plain(url).and_secret(bound_token()));
    assert_eq!(ticket("wss://gateway.example/?ticket=").misdirected(), None);
    let refused = ticket("wss://other.example/?ticket=")
        .misdirected()
        .unwrap();
    assert_eq!(refused.host(), Some("other.example"));
    // A URL no socket is opened to is judged as it is written.
    let unread = ticket("gopher://gateway.example/?ticket=")
        .misdirected()
        .unwrap();
    assert_eq!(unread.kind(), "hostless");
    let web = ticket("https://other.example/?ticket=")
        .misdirected()
        .unwrap();
    assert_eq!(web.host(), Some("other.example"));
    // A URL that is a secret whole is spelled as a web URL bound as it is.
    let whole = |url: &str| -> Handshake {
        let url: Secret<String> = Secret::named("GATEWAY_URL", url);
        Handshake::new(SecretText::secret(
            url.only_to(["gateway.example"]).unwrap(),
        ))
    };
    assert_eq!(
        whole("wss://gateway.example/?ticket=tk").misdirected(),
        None
    );
    let refused = whole("wss://other.example/?ticket=tk")
        .misdirected()
        .unwrap();
    assert_eq!(refused.secret(), Some("GATEWAY_URL"));
    assert_eq!(refused.host(), Some("other.example"));
    // And the socket's URL spelled from a web URL that is one is bound too.
    let web: Secret<String> = Secret::named("GATEWAY_URL", "https://other.example/");
    let web = SecretText::secret(web.only_to(["gateway.example"]).unwrap());
    let moved = Handshake::new("wss://gateway.example/")
        .at_web(&web)
        .unwrap();
    assert_eq!(moved.misdirected().unwrap().host(), Some("other.example"));
    // And a handshake that carries no bound secret is held to nothing.
    let free = Handshake::new("wss://other.example/")
        .header("authorization", SecretText::secret(Secret::new("tok-4f9a")));
    assert_eq!(free.misdirected(), None);
    assert_eq!(Handshake::new("https://other.example/").misdirected(), None);
}

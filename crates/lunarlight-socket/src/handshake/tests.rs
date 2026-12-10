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

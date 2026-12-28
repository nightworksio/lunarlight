use lunarlight_secret::Secret;

use super::*;
use crate::{Headers, Method, Request};

#[test]
fn a_header_is_known_however_it_is_spelled() {
    for name in ["Authorization", "X_API_KEY", " set-cookie "] {
        assert!(carries(name), "{name}");
    }
    assert!(!carries("accept"));
}

#[test]
fn the_credential_goes_and_what_is_around_it_stays() {
    for (name, value, masked_as) in [
        ("Authorization", "Bearer a b", "Bearer [REDACTED]"),
        ("proxy-authorization", "a", "[REDACTED]"),
        ("Authorization", "Bot [REDACTED:KEY]", "Bot [REDACTED:KEY]"),
        ("Set-Cookie", "a=b=c; Path=/", "a=[REDACTED]; Path=/"),
        ("Set-Cookie", "a=; Max-Age=0", "a=; Max-Age=0"),
        ("Set-Cookie", "a", "[REDACTED]"),
        ("Cookie", "a=1; b=2", "a=[REDACTED]; b=[REDACTED]"),
        ("X-Api-Key", "a b=c", "[REDACTED]"),
    ] {
        assert_eq!(masked(name, value), masked_as, "{value}");
    }
}

#[test]
fn a_marker_is_what_a_secret_is_shown_as_and_nothing_more() {
    let longest = format!("[REDACTED:{}]", "n".repeat(MOST_MARKER_CHARS));
    for marker in ["[REDACTED]", "[REDACTED:A]", longest.as_str()] {
        assert!(is_marker(marker), "{marker}");
    }
    let longer = format!("[REDACTED:{}]", "n".repeat(MOST_MARKER_CHARS + 1));
    for text in [
        "",
        "[REDACTED",
        "[REDACTED:]",
        "[REDACTED:A",
        "[REDACTED:A B]",
        "[REDACTED:A]]",
        "[REDACTED]x",
        "x[REDACTED]",
        "[REDACTED][REDACTED:A]",
        longer.as_str(),
    ] {
        assert!(!is_marker(text), "{text}");
    }
}

#[test]
fn the_credentials_of_a_value_are_what_is_masked_in_it() {
    let found = |name, value| credentials(name, value).collect::<Vec<_>>();
    assert_eq!(found("Cookie", "a=1; b=; c=[REDACTED:C]; d=2"), ["1", "2"]);
    assert_eq!(found("Authorization", "Bearer a"), ["a"]);
}

#[test]
fn a_credential_given_as_plain_text_is_shown_nowhere() {
    let mut headers = Headers::new();
    headers.add("Authorization", "Bearer given".into());
    let key: Secret<String> = Secret::named("KEY", "hunter2");
    headers.add("X-Api-Key", SecretText::default().and_secret(key));
    headers.add("X-Kind", "plain".into());
    let debug = r#"{"Authorization": "Bearer [REDACTED]", "X-Api-Key": "[REDACTED:KEY]", "X-Kind": "plain"}"#;
    assert_eq!(format!("{headers:?}"), debug);
    let lines = "Authorization: Bearer [REDACTED]\nX-Api-Key: [REDACTED:KEY]\nX-Kind: plain";
    assert_eq!(headers.to_string(), lines);
    let mut request = Request::new(Method::Get, "https://api.example/".into());
    request.headers = headers;
    let whole = format!("GET https://api.example/\n{lines}");
    assert_eq!(request.to_string(), whole);
    assert_eq!(request.with_body().to_string(), whole);
    assert!(format!("{request:?}").contains(debug), "{request:?}");
}

#[test]
fn a_header_withholds_what_its_name_says_is_a_credential() {
    for name in [
        "X-Gitlab-Token",
        "x_shopify_access_token",
        "Token",
        "X-Client-Secret",
        "openticket-identifier",
        "X-Gotify-Key",
        "Authorization",
        "X-Vendor-Api-Key",
        "X-Vendor-ApiKey",
        "X-Auth-Key",
        "X-Mytoken",
        "X-Pass",
        "X-Db-Pwd",
        "Ocp-Apim-Subscription-Key",
        "X-Functions-Key",
        "DD-APPLICATION-KEY",
        "X-Tokens",
        "X-Forwarded-Authorization",
        "X-Jwts",
        "Mcp-Session-Id",
        "Idempotency-Key-Secret",
        "X-Reset-Token",
        "X-Token-Count-Key",
        "X-SessionId",
        "X-Auth",
        "X-Tickets",
        "X-Authorizations",
        "X-OTPCode",
        "X-Session1",
        "X-Republic-Key",
        "X-Token-Reset-Code",
        "X-Token-At",
        "X-RateLimit-Access-Tokens",
        "X-Key-Id-Secret",
        "X-JWTs",
        "X-APIkey",
    ] {
        assert!(withholds(name), "{name}");
    }
    for name in [
        "Idempotency-Key",
        "Sec-WebSocket-Key",
        "X-Surrogate-Key",
        "X-Bypass",
        "X-Session-Count",
        "Public-Key-Pins",
        "X-Token-Count",
        "X-Rate-Limit-Remaining-Tokens",
        "x-ratelimit-limit-tokens",
        "X-OAuth-Scopes",
        "Access-Control-Allow-Credentials",
        "ETag",
        "X--Token--Count",
        "X-Token-Expires-At",
        "X-Api-Key-Id",
        "X-Input-Tokens",
        "X-Auth0-Client",
    ] {
        assert!(!withholds(name), "{name}");
    }
    assert!(!carries("x-gitlab-token"));
}

#[test]
fn a_url_in_a_header_is_shown_as_a_url() {
    let shown = |name, value: &str| shown(name, &SecretText::plain(value));
    let hidden = "https://a.example/x?[REDACTED]";
    for name in ["Location", "content_location", "REFERER"] {
        assert_eq!(shown(name, "https://a.example/x?t=1"), hidden);
    }
    assert_eq!(
        shown(
            "Link",
            "<https://a.example/x?t=1>; rel=next, </y?z>; rel=last"
        ),
        format!("<{hidden}>; rel=next, </y?[REDACTED]>; rel=last")
    );
    for (value, want) in [
        ("", ""),
        (" <a> ", " <a> "),
        ("</x?t=1", "[REDACTED]"),
        ("/x?t=1", "[REDACTED]"),
        ("</x> t=1", "[REDACTED]"),
        ("</x>;a, </y>, ", "</x>;a, </y>, "),
        ("t=1, </x>", "[REDACTED]"),
    ] {
        assert_eq!(shown("Link", value), want, "{value}");
    }
    assert_eq!(shown("Location", "/x t=1"), "[REDACTED]");
    assert_eq!(shown("Location", " /x "), " /x ");
}

#[test]
fn a_refresh_is_read_as_a_browser_reads_it() {
    for (value, want) in [
        ("", ""),
        ("5", "5"),
        (" 5.5 ", " 5.5 "),
        ("5;", "5;"),
        ("5; url=/x?t=1", "5; url=/x?[REDACTED]"),
        ("5 url=/x?t=1", "5 url=/x?[REDACTED]"),
        ("5 /x?t=1", "5 /x?[REDACTED]"),
        (".5,/x?t=1", ".5,/x?[REDACTED]"),
        ("5 ;\t/x?t=1", "5 ;\t/x?[REDACTED]"),
        ("5;URL = '/x?t=1' ", "5;URL = '/x?[REDACTED]' "),
        ("5; url=\"/x?t=1", "5; url=\"/x?[REDACTED]"),
        ("5; url='/x't=1", "5; url='/x'[REDACTED]"),
        ("5; url=''", "5; url=''"),
        ("5, '/x?t=1' ", "5, '/x?[REDACTED]' "),
        ("5; url='/x''y", "5; url='/x'[REDACTED]"),
        ("5; ur", "5; ur"),
        ("5; url/x?t=1", "5; url/x?[REDACTED]"),
        ("5; url=/a b", "5; url=[REDACTED]"),
        // A value that is none is read as a URL whole.
        ("5x?t=1", "5x?[REDACTED]"),
        ("/x?t=1", "/x?[REDACTED]"),
        ("x t=1", "[REDACTED]"),
        ("5x y", "[REDACTED]"),
        ("url=/a b", "[REDACTED]"),
        (";url=/x?t=1", ";[REDACTED]/x?[REDACTED]"),
    ] {
        assert_eq!(shown("Refresh", &SecretText::plain(value)), want, "{value}");
    }
}

#[test]
fn of_an_authorization_no_more_is_shown_than_a_scheme_that_is_known() {
    let named: Secret<String> = Secret::named("KEY", "hunter2");
    for (value, want) in [
        (SecretText::plain(""), ""),
        (SecretText::plain("Bearer "), "Bearer "),
        (SecretText::plain("hawk id=\"given\""), "hawk [REDACTED]"),
        (SecretText::plain("hunter2 "), "[REDACTED]"),
        (SecretText::plain("Bearer"), "[REDACTED]"),
        (
            SecretText::default().and_secret(named.clone()),
            "[REDACTED:KEY]",
        ),
        (SecretText::plain("Other ").and_secret(named), "[REDACTED]"),
    ] {
        assert_eq!(shown("Authorization", &value), want);
        assert_eq!(shown("x_original_authorization", &value), want);
    }
}

/// A text a stranger sends is read in time that grows with it. The most that is
/// looked at for each byte of a `Link`: itself, and what ends each of the runs
/// around a `;`.
const MOST_LOOKED: usize = 6;

#[test]
fn a_long_link_is_looked_at_once() {
    for (piece, reads) in [
        (";", true),
        ("; a=b", true),
        ("; a=\"b\\\"c\"", true),
        (",<x>", true),
        (", ", true),
        ("; a=\"b", false),
        ("<", false),
        ("; =", false),
    ] {
        let link = format!("<x>{}", piece.repeat(65_536 / piece.len()));
        let mut links = Links::new(&link);
        assert_eq!(links.read().is_some(), reads, "{piece}");
        assert!(links.looked <= MOST_LOOKED * link.len(), "{piece}");
        if reads {
            assert_eq!(links.shown, link, "{piece}");
        }
    }
}

#[test]
fn a_sub_protocol_after_a_credential_s_name_is_withheld() {
    assert_eq!(
        shown_protocols(&["access_token", "given", "chat"]),
        ["access_token", REDACTED, "chat"]
    );
}
